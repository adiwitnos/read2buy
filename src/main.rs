use core_config::SiteConfig;
use core_web::{init_tracing, serve};
use read2buy::{build_router, state::AppState};
use sea_orm::{ConnectOptions, Database};
use std::time::Duration;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    init_tracing("read2buy=info,tower_http=info");
    let config = SiteConfig::from_env()?;

    let mut opt = ConnectOptions::new(&config.database_url);
    opt.max_connections(15)
        .min_connections(2)
        .connect_timeout(Duration::from_secs(10));
    let db = Database::connect(opt).await?;

    let state = AppState::build(db, config.clone(), None)?;
    let app = build_router(state);

    tracing::info!("Read2Buy Rust server listening on {}", config.bind_addr);
    serve(&config.bind_addr, app).await?;
    Ok(())
}
