use core_config::SiteConfig;
use serde::Deserialize;
use std::time::Duration;

#[derive(Clone)]
pub struct TurnstileVerifier {
    client: reqwest::Client,
    secret_key: String,
    allowed_hostnames: Vec<String>,
    is_testing: bool,
}

#[derive(Deserialize)]
struct SiteVerifyResponse {
    success: bool,
    hostname: Option<String>,
}

impl TurnstileVerifier {
    pub fn from_config(cfg: &SiteConfig) -> Self {
        let client = reqwest::Client::builder()
            .timeout(Duration::from_secs(10))
            .build()
            .unwrap_or_default();
        Self {
            client,
            secret_key: cfg.turnstile_secret_key.clone(),
            allowed_hostnames: cfg.turnstile_hostnames.clone(),
            is_testing: cfg.is_testing(),
        }
    }

    pub async fn verify(
        &self,
        token: Option<&str>,
        remote_ip: Option<&str>,
    ) -> Result<(), &'static str> {
        let token = token.map(str::trim).unwrap_or("");

        if self.is_testing {
            if token == "invalid-test-token" {
                return Err("Verifikasi keamanan Cloudflare Turnstile gagal atau kedaluwarsa.");
            }
            return Ok(());
        }

        if self.secret_key.is_empty() {
            tracing::warn!("TURNSTILE_SECRET_KEY is not configured; bypassing verification in dev");
            return Ok(());
        }

        if token.is_empty() {
            return Err("Verifikasi keamanan (Cloudflare Turnstile) wajib diselesaikan.");
        }

        let mut form = vec![
            ("secret", self.secret_key.as_str()),
            ("response", token),
        ];
        if let Some(ip) = remote_ip
            && !ip.is_empty()
        {
            form.push(("remoteip", ip));
        }

        let resp = self
            .client
            .post("https://challenges.cloudflare.com/turnstile/v0/siteverify")
            .form(&form)
            .send()
            .await
            .map_err(|e| {
                tracing::error!("Cloudflare Turnstile request error: {e}");
                "Gagal memverifikasi keamanan Turnstile. Silakan coba kembali beberapa saat lagi."
            })?;

        if !resp.status().is_success() {
            return Err("Verifikasi keamanan Cloudflare Turnstile gagal atau kedaluwarsa.");
        }

        let body: SiteVerifyResponse = resp.json().await.map_err(|_| {
            "Verifikasi keamanan Cloudflare Turnstile gagal atau kedaluwarsa."
        })?;

        if !body.success {
            return Err("Verifikasi keamanan Cloudflare Turnstile gagal atau kedaluwarsa. Silakan refresh halaman dan coba lagi.");
        }

        if !self.allowed_hostnames.is_empty() {
            let host_ok = body
                .hostname
                .as_deref()
                .map(|h| self.allowed_hostnames.iter().any(|allowed| allowed.eq_ignore_ascii_case(h)))
                .unwrap_or(false);
            if !host_ok {
                return Err("Hostname verifikasi Turnstile tidak cocok dengan konfigurasi situs.");
            }
        }

        Ok(())
    }
}
