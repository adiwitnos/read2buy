use async_trait::async_trait;
use core_config::SiteConfig;
use lettre::{
    message::{header::ContentType, Mailbox},
    transport::smtp::authentication::Credentials,
    AsyncSmtpTransport, AsyncTransport, Message, Tokio1Executor,
};
use std::sync::{Arc, Mutex};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum MailError {
    #[error("Invalid email address: {0}")]
    Address(String),
    #[error("Failed to build email: {0}")]
    Build(String),
    #[error("Failed to send email: {0}")]
    Transport(String),
}

#[derive(Debug, Clone)]
pub struct EmailMessage {
    pub to: String,
    pub subject: String,
    pub html_body: String,
    pub text_body: String,
}

#[async_trait]
pub trait Mailer: Send + Sync {
    async fn send(&self, msg: EmailMessage) -> Result<(), MailError>;
}

#[derive(Clone)]
pub struct SmtpMailer {
    from: Mailbox,
    transport: Option<AsyncSmtpTransport<Tokio1Executor>>,
    log_only: bool,
}

impl SmtpMailer {
    pub fn from_config(cfg: &SiteConfig) -> Result<Self, MailError> {
        let from_addr = cfg
            .mail_from_address
            .parse()
            .map_err(|e| MailError::Address(format!("{}: {e}", cfg.mail_from_address)))?;
        let from = Mailbox::new(Some(cfg.mail_from_name.clone()), from_addr);

        if cfg.mail_mailer.eq_ignore_ascii_case("log") {
            return Ok(Self {
                from,
                transport: None,
                log_only: true,
            });
        }

        let builder = match cfg.mail_encryption.to_lowercase().as_str() {
            "tls" | "starttls" => AsyncSmtpTransport::<Tokio1Executor>::starttls_relay(&cfg.mail_host)
                .map_err(|e| MailError::Transport(e.to_string()))?
                .port(cfg.mail_port),
            "ssl" | "smtps" => AsyncSmtpTransport::<Tokio1Executor>::relay(&cfg.mail_host)
                .map_err(|e| MailError::Transport(e.to_string()))?
                .port(cfg.mail_port),
            _ => AsyncSmtpTransport::<Tokio1Executor>::builder_dangerous(&cfg.mail_host)
                .port(cfg.mail_port),
        };

        let builder = if let (Some(u), Some(p)) = (&cfg.mail_username, &cfg.mail_password) {
            builder.credentials(Credentials::new(u.clone(), p.clone()))
        } else {
            builder
        };

        Ok(Self {
            from,
            transport: Some(builder.build()),
            log_only: false,
        })
    }
}

#[async_trait]
impl Mailer for SmtpMailer {
    async fn send(&self, msg: EmailMessage) -> Result<(), MailError> {
        if self.log_only {
            tracing::info!(to = %msg.to, subject = %msg.subject, "log mailer captured email");
            return Ok(());
        }

        let to_addr = msg
            .to
            .parse()
            .map_err(|e| MailError::Address(format!("{}: {e}", msg.to)))?;
        let email = Message::builder()
            .from(self.from.clone())
            .to(Mailbox::new(None, to_addr))
            .subject(&msg.subject)
            .multipart(
                lettre::message::MultiPart::alternative()
                    .singlepart(
                        lettre::message::SinglePart::builder()
                            .header(ContentType::TEXT_PLAIN)
                            .body(msg.text_body),
                    )
                    .singlepart(
                        lettre::message::SinglePart::builder()
                            .header(ContentType::TEXT_HTML)
                            .body(msg.html_body),
                    ),
            )
            .map_err(|e| MailError::Build(e.to_string()))?;

        if let Some(ref transport) = self.transport {
            transport
                .send(email)
                .await
                .map_err(|e| MailError::Transport(e.to_string()))?;
        }
        Ok(())
    }
}

/// In-memory mailer for deterministic parity tests.
#[derive(Clone, Default)]
pub struct MemoryMailer {
    sent: Arc<Mutex<Vec<EmailMessage>>>,
}

impl MemoryMailer {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn messages(&self) -> Vec<EmailMessage> {
        self.sent.lock().expect("mail lock").clone()
    }
}

#[async_trait]
impl Mailer for MemoryMailer {
    async fn send(&self, msg: EmailMessage) -> Result<(), MailError> {
        self.sent.lock().expect("mail lock").push(msg);
        Ok(())
    }
}
