use core_config::SiteConfig;
use core_web::{init_tracing, serve};
use read2buy::{build_router, state::AppState};
use sea_orm::{ConnectOptions, ConnectionTrait, Database, DbBackend};
use std::time::Duration;

async fn ensure_mfa_schema(db: &sea_orm::DatabaseConnection) -> anyhow::Result<()> {
    let backend = db.get_database_backend();
    let (query, field) = if backend == DbBackend::Sqlite {
        ("PRAGMA table_info(users)", "name")
    } else {
        ("SHOW COLUMNS FROM users", "Field")
    };
    let rows = db.query_all(sea_orm::Statement::from_string(backend, query)).await?;
    let columns: std::collections::HashSet<String> = rows.iter()
        .filter_map(|row| row.try_get::<String>("", field).ok()).collect();
    for (name, definition) in [
        ("totp_secret", "TEXT"),
        ("totp_enabled", "INTEGER NOT NULL DEFAULT 0"),
        ("totp_recovery_codes", "TEXT"),
        ("totp_last_step", "BIGINT"),
    ] {
        if !columns.contains(name) {
            db.execute(sea_orm::Statement::from_string(backend, format!("ALTER TABLE users ADD COLUMN {name} {definition}"))).await?;
        }
    }
    Ok(())
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    init_tracing("read2buy=info,tower_http=info");
    let config = SiteConfig::from_env()?;

    let mut opt = ConnectOptions::new(&config.database_url);
    opt.max_connections(15)
        .min_connections(2)
        .connect_timeout(Duration::from_secs(10));
    let db = Database::connect(opt).await?;
    if config.database_url.starts_with("sqlite:") {
        db.execute_unprepared(
            "PRAGMA journal_mode = WAL; PRAGMA synchronous = NORMAL; PRAGMA busy_timeout = 5000; PRAGMA foreign_keys = ON;",
        )
        .await?;
    }

    let state = AppState::build(db.clone(), config.clone(), None)?;
    ensure_mfa_schema(&db).await?;
    let app = build_router(state);

    tracing::info!("Read2Buy Rust server listening on {}", config.bind_addr);
    serve(&config.bind_addr, app).await?;
    Ok(())
}
