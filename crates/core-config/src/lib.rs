use std::env;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum ConfigError {
    #[error("Missing required environment variable: {0}")]
    MissingVar(&'static str),
    #[error("Invalid value for {0}: {1}")]
    InvalidVar(&'static str, String),
}

#[derive(Debug, Clone)]
pub struct SiteConfig {
    pub app_name: String,
    pub app_url: String,
    pub app_env: String,
    pub bind_addr: String,
    pub database_url: String,
    pub session_cookie_name: String,
    pub session_lifetime_minutes: i64,
    pub turnstile_site_key: String,
    pub turnstile_secret_key: String,
    pub turnstile_hostnames: Vec<String>,
    pub mail_mailer: String,
    pub mail_host: String,
    pub mail_port: u16,
    pub mail_username: Option<String>,
    pub mail_password: Option<String>,
    pub mail_encryption: String,
    pub mail_from_address: String,
    pub mail_from_name: String,
    pub media_storage_dir: String,
    pub ipaymu_env: String,
    pub ipaymu_va: String,
    pub ipaymu_api_key: String,
    pub ipaymu_fee_direction: String,
    pub seo_location_min_candidates: usize,
    pub seo_taxonomy_min_candidates: usize,
    pub sitemap_max_urls_per_file: usize,
}

impl SiteConfig {
    pub fn from_env() -> Result<Self, ConfigError> {
        let _ = dotenvy::dotenv();

        let app_name = env::var("APP_NAME").unwrap_or_else(|_| "BursaJodoh".to_string());
        let raw_url = env::var("APP_URL").unwrap_or_else(|_| "https://bursajodoh.com".to_string());
        let app_url = normalize_base_url(&raw_url);
        let app_env = env::var("APP_ENV").unwrap_or_else(|_| "local".to_string());
        let bind_addr = env::var("BIND_ADDR").unwrap_or_else(|_| "127.0.0.1:9001".to_string());
        let database_url = env::var("DATABASE_URL")
            .map_err(|_| ConfigError::MissingVar("DATABASE_URL"))?;

        let session_cookie_name = env::var("SESSION_COOKIE_NAME")
            .unwrap_or_else(|_| format!("{}_session", app_name.to_lowercase()));
        let session_lifetime_minutes = parse_usize_env("SESSION_LIFETIME", 120)? as i64;

        let turnstile_site_key = env::var("TURNSTILE_SITE_KEY").unwrap_or_default();
        let turnstile_secret_key = env::var("TURNSTILE_SECRET_KEY").unwrap_or_default();
        let turnstile_hostnames = env::var("TURNSTILE_HOSTNAMES")
            .unwrap_or_default()
            .split(',')
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect();

        let mail_mailer = env::var("MAIL_MAILER").unwrap_or_else(|_| "smtp".to_string());
        let mail_host = env::var("MAIL_HOST").unwrap_or_else(|_| "127.0.0.1".to_string());
        let mail_port = parse_usize_env("MAIL_PORT", 1025)? as u16;
        let mail_username = env::var("MAIL_USERNAME").ok().filter(|s| !s.trim().is_empty());
        let mail_password = env::var("MAIL_PASSWORD").ok().filter(|s| !s.trim().is_empty());
        let mail_encryption = env::var("MAIL_ENCRYPTION").unwrap_or_else(|_| "none".to_string());
        let mail_from_address = env::var("MAIL_FROM_ADDRESS")
            .unwrap_or_else(|_| "noreply@bursajodoh.com".to_string());
        let mail_from_name = env::var("MAIL_FROM_NAME").unwrap_or_else(|_| app_name.clone());
        let media_storage_dir = env::var("MEDIA_STORAGE_DIR").unwrap_or_else(|_| "storage".to_string());
        let ipaymu_env = env::var("IPAYMU_ENV").unwrap_or_else(|_| "sandbox".to_string());
        let ipaymu_va = env::var("IPAYMU_VA").unwrap_or_default();
        let ipaymu_api_key = env::var("IPAYMU_API_KEY").unwrap_or_default();
        let ipaymu_fee_direction = env::var("IPAYMU_FEE_DIRECTION").unwrap_or_else(|_| "merchant".to_string());

        let seo_location_min_candidates = parse_usize_env("SEO_LOCATION_MIN_CANDIDATES", 5)?;
        let seo_taxonomy_min_candidates = parse_usize_env("SEO_TAXONOMY_MIN_CANDIDATES", 1)?;
        let sitemap_max_urls_per_file = parse_usize_env("SITEMAP_MAX_URLS_PER_FILE", 40_000)?;

        Ok(Self {
            app_name,
            app_url,
            app_env,
            bind_addr,
            database_url,
            session_cookie_name,
            session_lifetime_minutes,
            turnstile_site_key,
            turnstile_secret_key,
            turnstile_hostnames,
            mail_mailer,
            mail_host,
            mail_port,
            mail_username,
            mail_password,
            mail_encryption,
            mail_from_address,
            mail_from_name,
            media_storage_dir,
            ipaymu_env,
            ipaymu_va,
            ipaymu_api_key,
            ipaymu_fee_direction,
            seo_location_min_candidates,
            seo_taxonomy_min_candidates,
            sitemap_max_urls_per_file,
        })
    }

    pub fn for_testing(database_url: impl Into<String>) -> Self {
        Self {
            app_name: "BursaJodoh".to_string(),
            app_url: "https://bursajodoh.com".to_string(),
            app_env: "testing".to_string(),
            bind_addr: "127.0.0.1:0".to_string(),
            database_url: database_url.into(),
            session_cookie_name: "bursajodoh_session".to_string(),
            session_lifetime_minutes: 120,
            turnstile_site_key: String::new(),
            turnstile_secret_key: String::new(),
            turnstile_hostnames: vec![],
            mail_mailer: "log".to_string(),
            mail_host: "127.0.0.1".to_string(),
            mail_port: 1025,
            mail_username: None,
            mail_password: None,
            mail_encryption: "none".to_string(),
            mail_from_address: "noreply@bursajodoh.com".to_string(),
            mail_from_name: "BursaJodoh".to_string(),
            media_storage_dir: "storage".to_string(),
            ipaymu_env: "sandbox".to_string(),
            ipaymu_va: "1179000899".to_string(),
            ipaymu_api_key: "test-key".to_string(),
            ipaymu_fee_direction: "merchant".to_string(),
            seo_location_min_candidates: 5,
            seo_taxonomy_min_candidates: 1,
            sitemap_max_urls_per_file: 40_000,
        }
    }

    pub fn is_testing(&self) -> bool {
        self.app_env.eq_ignore_ascii_case("testing")
    }

    pub fn is_production(&self) -> bool {
        self.app_env.eq_ignore_ascii_case("production")
    }
}

pub fn normalize_base_url(raw: &str) -> String {
    let trimmed = raw.trim().trim_end_matches('/');
    if let Some(rest) = trimmed.strip_prefix("https://www.") {
        format!("https://{rest}")
    } else if let Some(rest) = trimmed.strip_prefix("http://www.") {
        format!("https://{rest}")
    } else if let Some(rest) = trimmed.strip_prefix("http://") {
        if rest.starts_with("127.0.0.1") || rest.starts_with("localhost") {
            trimmed.to_string()
        } else {
            format!("https://{rest}")
        }
    } else {
        trimmed.to_string()
    }
}

fn parse_usize_env(key: &'static str, default: usize) -> Result<usize, ConfigError> {
    match env::var(key) {
        Ok(val) if !val.trim().is_empty() => val
            .trim()
            .parse::<usize>()
            .map_err(|_| ConfigError::InvalidVar(key, val)),
        _ => Ok(default),
    }
}

#[cfg(test)]
mod tests {
    use super::normalize_base_url;

    #[test]
    fn normalizes_www_and_trailing_slash() {
        assert_eq!(normalize_base_url("https://www.bursajodoh.com/"), "https://bursajodoh.com");
        assert_eq!(normalize_base_url("http://bursajodoh.com/"), "https://bursajodoh.com");
        assert_eq!(normalize_base_url("http://127.0.0.1:9001/"), "http://127.0.0.1:9001");
    }
}
