use core_auth::{DbSessionManager, RateLimiter, TurnstileVerifier, TotpSecretCipher};
use core_config::SiteConfig;
use core_mail::{Mailer, SmtpMailer};
use sea_orm::DatabaseConnection;
use serde_json::Value;
use std::{env, fs, path::PathBuf, sync::Arc};

#[derive(Clone, Debug)]
pub struct RuntimeConfig {
    pub workspace_root: PathBuf,
    pub static_root: PathBuf,
    pub media_storage_dir: PathBuf,
    pub css_asset: String,
    pub js_asset: String,
    pub fonts_css_asset: String,
    pub turnstile_site_key: String,
}

impl RuntimeConfig {
    pub fn from_env(cfg: &SiteConfig) -> Self {
        let workspace_root = env::var("READ2BUY_WORKSPACE_ROOT")
            .ok()
            .filter(|s| !s.trim().is_empty())
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("."));

        let static_root = env::var("STATIC_ROOT")
            .ok()
            .filter(|s| !s.trim().is_empty())
            .map(PathBuf::from)
            .unwrap_or_else(|| workspace_root.join("static"));

        let media_storage_dir = env::var("MEDIA_STORAGE_DIR")
            .ok()
            .filter(|s| !s.trim().is_empty())
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from(&cfg.media_storage_dir));

        let manifest: Value = fs::read(static_root.join("build/manifest.json"))
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or(Value::Null);

        let asset_for = |entry: &str, fallback: &str| {
            manifest
                .get(entry)
                .and_then(|v| v.get("file"))
                .and_then(|v| v.as_str())
                .unwrap_or(fallback)
                .to_string()
        };

        Self {
            workspace_root,
            static_root,
            media_storage_dir,
            css_asset: asset_for("resources/css/app.css", "assets/app-BDsQ4qR7.css"),
            js_asset: asset_for("resources/js/app.js", "assets/app-BvRk9kiK.js"),
            fonts_css_asset: asset_for("_fonts-DqppEDJS.css", "assets/fonts-DqppEDJS.css"),
            turnstile_site_key: cfg.turnstile_site_key.clone(),
        }
    }
}

#[derive(Clone)]
pub struct AppState {
    pub config: SiteConfig,
    pub runtime: RuntimeConfig,
    pub db: DatabaseConnection,
    pub sessions: DbSessionManager,
    pub rate_limiter: RateLimiter,
    pub turnstile: TurnstileVerifier,
    pub mfa_cipher: TotpSecretCipher,
    pub mailer: Arc<dyn Mailer>,
    pub secure_cookie: bool,
}

impl AppState {
    pub fn build(db: DatabaseConnection, config: SiteConfig, mailer: Option<Arc<dyn Mailer>>) -> anyhow::Result<Self> {
        let key = env::var("MFA_ENCRYPTION_KEY").or_else(|_| env::var("APP_KEY"))
            .unwrap_or_else(|_| if config.is_testing() { "read2buy-only-testing-key-material-32-bytes".into() } else { String::new() });
        let mfa_cipher = TotpSecretCipher::from_key_material(&key)?;
        let secure_cookie = config.is_production();
        let runtime = RuntimeConfig::from_env(&config);
        let sessions = DbSessionManager::new(
            db.clone(),
            config.session_cookie_name.clone(),
            config.session_lifetime_minutes,
            secure_cookie,
        );
        let rate_limiter = RateLimiter::new(60);
        let turnstile = TurnstileVerifier::from_config(&config);
        let mailer: Arc<dyn Mailer> = match mailer {
            Some(m) => m,
            None => Arc::new(SmtpMailer::from_config(&config)?),
        };
        Ok(Self {
            config,
            runtime,
            db,
            sessions,
            rate_limiter,
            turnstile,
            mfa_cipher,
            mailer,
            secure_cookie,
        })
    }
}
