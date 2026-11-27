param(
    [string]$AppName = "read2buy",
    [string]$SshConfig = "H:\laragon\www\read2buy\.deploy\ssh_config",
    [string]$VpsHost = "read2buy-vps",
    [string]$HealthUrl = "https://read2buy.com/up",
    [switch]$SkipBuild
)
$ErrorActionPreference = "Stop"

$sshExe = "C:\Windows\System32\OpenSSH\ssh.exe"
$scpExe = "C:\Windows\System32\OpenSSH\scp.exe"

if (-not (Test-Path $SshConfig)) {
    throw "SSH config tidak ditemukan: $SshConfig"
}

if (-not $SkipBuild) {
    Write-Host "[1/4] Running clippy + tests + musl release build in WSL2 ($AppName)..."
    wsl -d Ubuntu -u adidaya -- bash -c "set -e; source `$HOME/.cargo/env; cd ~/projects/$AppName && cargo clippy --all-targets -- -D warnings && cargo test -- --test-threads=1 && cargo build --release --target x86_64-unknown-linux-musl"
    if ($LASTEXITCODE -ne 0) { throw "WSL build/test failed" }
}

Write-Host "[2/4] Packaging release bundle..."
$bundle = "/tmp/${AppName}_release.tar.gz"
wsl -d Ubuntu -u adidaya -- bash -c "set -e; cd ~/projects/$AppName; tar --exclude='__pycache__' --exclude='*.pyc' -czf $bundle -C target/x86_64-unknown-linux-musl/release $AppName -C ~/projects/$AppName static templates -C ~/projects/$AppName/deploy/templates ."
if ($LASTEXITCODE -ne 0) { throw "Packaging failed" }

Write-Host "[3/4] Uploading bundle to ${VpsHost}..."
$winBundle = if (Test-Path "\\wsl.localhost\Ubuntu$bundle") { "\\wsl.localhost\Ubuntu$bundle" } else { "\\wsl$\Ubuntu$bundle" }
& $scpExe -F $SshConfig $winBundle "${VpsHost}:/tmp/${AppName}_release.tar.gz"
if ($LASTEXITCODE -ne 0) { throw "SCP upload failed" }

& $sshExe -F $SshConfig $VpsHost "sudo mkdir -p /var/www/${AppName}-rust/current/deploy && sudo tar -xzf /tmp/${AppName}_release.tar.gz -C /var/www/${AppName}-rust/current && sudo mv -f /var/www/${AppName}-rust/current/*.service /var/www/${AppName}-rust/current/nginx-*.conf /var/www/${AppName}-rust/current/deploy/ 2>/dev/null || true; sudo chmod +x /var/www/${AppName}-rust/current/$AppName && sudo chown -R sumo_${AppName}:sumo_${AppName} /var/www/${AppName}-rust && if systemctl is-enabled --quiet ${AppName}-rust 2>/dev/null; then sudo systemctl restart ${AppName}-rust; fi"
if ($LASTEXITCODE -ne 0) { throw "Remote unpack/restart failed" }

Write-Host "[4/4] Verifying health endpoint $HealthUrl ..."
Start-Sleep -Seconds 2
$res = Invoke-WebRequest -Uri $HealthUrl -UseBasicParsing
if ($res.StatusCode -ne 200) { throw "Healthcheck failed: $($res.StatusCode)" }
Write-Host "Deploy OK ($($res.StatusCode)): $($res.Content)"
