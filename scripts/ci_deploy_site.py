#!/usr/bin/env python3
"""Install one Rust site release on its VPS after a consistent database backup."""

from __future__ import annotations

import datetime as dt
import gzip
import hashlib
import os
import re
import shutil
import sqlite3
import stat
import subprocess
import sys
import time
import urllib.request
from pathlib import Path
from urllib.parse import unquote, urlparse

SITES = {"read2buy"}


def config(path: Path) -> dict[str, str]:
    values: dict[str, str] = {}
    for raw in path.read_text().splitlines():
        line = raw.strip()
        if not line or line.startswith("#") or "=" not in line:
            continue
        key, value = line.split("=", 1)
        values[key.strip()] = value.strip().strip("\"'")
    return values


def backup_database(site: str, root: Path, values: dict[str, str], backup: Path, stamp: str) -> Path:
    url = values["DATABASE_URL"]
    if url.startswith("sqlite:"):
        raw_path = url.removeprefix("sqlite://").removeprefix("sqlite:").split("?", 1)[0]
        database = Path(raw_path)
        if not database.is_absolute():
            database = root / database
        if not database.is_file():
            raise RuntimeError("SQLite database file is missing")
        dest = backup / f"{site}-{stamp}.sqlite"
        source = sqlite3.connect(f"file:{database}?mode=ro", uri=True)
        target = sqlite3.connect(dest)
        try:
            source.backup(target)
        finally:
            source.close()
            target.close()
    elif url.startswith("mysql://") or url.startswith("mariadb://"):
        parsed = urlparse(url)
        dest = backup / f"{site}-{stamp}.sql.gz"
        env = os.environ.copy()
        env["MYSQL_PWD"] = unquote(parsed.password or "")
        args = [
            "mysqldump", "--single-transaction", "--no-tablespaces",
            "-h", parsed.hostname or "127.0.0.1", "-P", str(parsed.port or 3306),
            "-u", unquote(parsed.username or ""), parsed.path.lstrip("/"),
        ]
        with gzip.open(dest, "wb") as out:
            result = subprocess.run(args, env=env, stdout=out, stderr=subprocess.PIPE, check=False)
        if result.returncode:
            dest.unlink(missing_ok=True)
            raise RuntimeError("MariaDB backup failed")
    else:
        raise RuntimeError("Unsupported database URL scheme")
    dest.chmod(0o600)
    return dest


def probe(bind: str) -> None:
    host, port = bind.rsplit(":", 1)
    host = host.strip("[]")
    if host in {"0.0.0.0", "::", ""}:
        host = "127.0.0.1"
    if not port.isdecimal():
        raise RuntimeError("Invalid BIND_ADDR port")
    base = f"http://{host}:{port}"
    for path in ("/up", "/login"):
        last_error: Exception | None = None
        for _ in range(10):
            try:
                with urllib.request.urlopen(base + path, timeout=3) as response:
                    if response.status != 200:
                        raise RuntimeError(f"{path} returned {response.status}")
                break
            except Exception as error:
                last_error = error
                time.sleep(1)
        else:
            raise RuntimeError(f"Health probe failed for {path}: {last_error}")


def deploy(site: str, source: Path, digest: str) -> None:
    if os.geteuid() != 0:
        raise RuntimeError("Run as root through sudo")
    if site not in SITES or not re.fullmatch(r"[0-9a-f]{64}", digest):
        raise RuntimeError("Invalid site or digest")
    if source != Path(f"/tmp/sumo-{site}-{digest}.new"):
        raise RuntimeError("Unexpected artifact path")
    if not stat.S_ISREG(source.lstat().st_mode):
        raise RuntimeError("Artifact must be a regular file")
    if hashlib.sha256(source.read_bytes()).hexdigest() != digest:
        raise RuntimeError("Artifact checksum mismatch")

    root = Path(f"/var/www/{site}-rust/current")
    destination = root / site
    service = f"{site}-rust.service"
    values = config(root / ".env")
    if not values.get("MFA_ENCRYPTION_KEY") and not values.get("APP_KEY"):
        raise RuntimeError("2FA encryption key is missing")
    old = destination.stat()
    backup = Path("/var/backups/sumopod-ci")
    backup.mkdir(parents=True, exist_ok=True)
    backup.chmod(0o700)
    stamp = dt.datetime.now(dt.timezone.utc).strftime("%Y%m%dT%H%M%SZ")
    db_backup = backup_database(site, root, values, backup, stamp)
    env_backup = backup / f"{site}-{stamp}.env"
    shutil.copy2(root / ".env", env_backup)
    env_backup.chmod(0o600)
    binary_backup = backup / f"{site}-{stamp}.binary"
    shutil.copy2(destination, binary_backup)
    staged = destination.with_name(destination.name + ".ci-new")
    shutil.copy2(source, staged)
    os.chown(staged, old.st_uid, old.st_gid)
    staged.chmod(stat.S_IMODE(old.st_mode))

    installed = False
    try:
        os.replace(staged, destination)
        installed = True
        subprocess.run(["systemctl", "restart", service], check=True)
        subprocess.run(["systemctl", "is-active", "--quiet", service], check=True)
        probe(values["BIND_ADDR"])
    except Exception:
        if installed:
            shutil.copy2(binary_backup, staged)
            os.chown(staged, old.st_uid, old.st_gid)
            staged.chmod(stat.S_IMODE(old.st_mode))
            os.replace(staged, destination)
            subprocess.run(["systemctl", "restart", service], check=False)
        raise
    finally:
        staged.unlink(missing_ok=True)
    source.unlink(missing_ok=True)
    print(f"{site}: active; database backup {db_backup.name}; binary backup {binary_backup.name}")


if __name__ == "__main__":
    if len(sys.argv) != 4:
        raise SystemExit("usage: ci_deploy_site.py SITE ARTIFACT SHA256")
    deploy(sys.argv[1], Path(sys.argv[2]), sys.argv[3])
