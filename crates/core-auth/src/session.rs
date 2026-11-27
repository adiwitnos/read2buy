use axum_extra::extract::cookie::{Cookie, CookieJar, SameSite};
use chrono::Utc;
use rand::{distributions::Alphanumeric, Rng};
use sea_orm::{ConnectionTrait, DatabaseBackend, DatabaseConnection, Statement};
use serde::{Deserialize, Serialize};
use subtle::ConstantTimeEq;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionData {
    pub id: String,
    pub user_id: Option<u64>,
    pub csrf_token: String,
    pub remember: bool,
    pub flash_status: Option<String>,
    pub flash_error: Option<String>,
}

impl SessionData {
    pub fn verify_csrf(&self, submitted: &str) -> bool {
        !submitted.is_empty()
            && self
                .csrf_token
                .as_bytes()
                .ct_eq(submitted.as_bytes())
                .into()
    }
}

#[derive(Clone)]
pub struct DbSessionManager {
    db: DatabaseConnection,
    cookie_name: String,
    lifetime_seconds: i64,
    secure_cookie: bool,
}

impl DbSessionManager {
    pub fn new(
        db: DatabaseConnection,
        cookie_name: String,
        lifetime_minutes: i64,
        secure_cookie: bool,
    ) -> Self {
        Self {
            db,
            cookie_name,
            lifetime_seconds: lifetime_minutes.max(5) * 60,
            secure_cookie,
        }
    }

    pub fn cookie_name(&self) -> &str {
        &self.cookie_name
    }

    pub fn random_token(len: usize) -> String {
        rand::thread_rng()
            .sample_iter(&Alphanumeric)
            .take(len)
            .map(char::from)
            .collect()
    }

    pub async fn load_or_create(&self, jar: &CookieJar) -> Result<(SessionData, bool), sea_orm::DbErr> {
        let backend = self.db.get_database_backend();
        let now_ts = Utc::now().timestamp();

        if let Some(cookie) = jar.get(&self.cookie_name) {
            let sid = cookie.value().to_string();
            if let Some(row) = self
                .db
                .query_one(Statement::from_sql_and_values(
                    backend,
                    "SELECT user_id, payload, last_activity FROM sessions WHERE id = ?",
                    [sid.clone().into()],
                ))
                .await?
            {
                let last_act: i64 = row.try_get("", "last_activity").unwrap_or(0);
                if now_ts - last_act <= self.lifetime_seconds {
                    let payload_str: String = row.try_get("", "payload").unwrap_or_default();
                    let db_uid: Option<u64> = row.try_get("", "user_id").ok().flatten();
                    if let Ok(mut parsed) = serde_json::from_str::<SessionData>(&payload_str) {
                        parsed.id = sid;
                        parsed.user_id = db_uid.or(parsed.user_id);
                        return Ok((parsed, false));
                    }
                }
                let _ = self.delete_by_id(&sid).await;
            }
        }

        let fresh = SessionData {
            id: Self::random_token(40),
            user_id: None,
            csrf_token: Self::random_token(40),
            remember: false,
            flash_status: None,
            flash_error: None,
        };
        self.upsert(&fresh, None, None).await?;
        Ok((fresh, true))
    }

    pub async fn save(
        &self,
        data: &SessionData,
        ip: Option<&str>,
        user_agent: Option<&str>,
    ) -> Result<(), sea_orm::DbErr> {
        self.upsert(data, ip, user_agent).await
    }

    /// Regenerates session ID upon authentication and enforces strict single-active session for non-admins.
    pub async fn login_regenerate(
        &self,
        old_session: &SessionData,
        user_id: u64,
        remember: bool,
        enforce_single_session: bool,
        ip: Option<&str>,
        user_agent: Option<&str>,
    ) -> Result<SessionData, sea_orm::DbErr> {
        let _ = self.delete_by_id(&old_session.id).await;

        let new_session = SessionData {
            id: Self::random_token(40),
            user_id: Some(user_id),
            csrf_token: Self::random_token(40),
            remember,
            flash_status: None,
            flash_error: None,
        };
        self.upsert(&new_session, ip, user_agent).await?;

        if enforce_single_session {
            let backend = self.db.get_database_backend();
            self.db
                .execute(Statement::from_sql_and_values(
                    backend,
                    "DELETE FROM sessions WHERE user_id = ? AND id != ?",
                    [user_id.into(), new_session.id.clone().into()],
                ))
                .await?;
        }

        Ok(new_session)
    }

    pub async fn logout(&self, session_id: &str) -> Result<(), sea_orm::DbErr> {
        self.delete_by_id(session_id).await
    }

    pub fn build_cookie(&self, session: &SessionData) -> Cookie<'static> {
        let mut builder = Cookie::build((self.cookie_name.clone(), session.id.clone()))
            .path("/")
            .http_only(true)
            .same_site(SameSite::Lax)
            .secure(self.secure_cookie);
        if session.remember {
            builder = builder.max_age(time::Duration::days(30));
        }
        builder.build()
    }

    pub fn build_removal_cookie(&self) -> Cookie<'static> {
        Cookie::build((self.cookie_name.clone(), ""))
            .path("/")
            .http_only(true)
            .same_site(SameSite::Lax)
            .max_age(time::Duration::ZERO)
            .build()
    }

    async fn upsert(
        &self,
        data: &SessionData,
        ip: Option<&str>,
        user_agent: Option<&str>,
    ) -> Result<(), sea_orm::DbErr> {
        let backend = self.db.get_database_backend();
        let payload = serde_json::to_string(data).unwrap_or_else(|_| "{}".to_string());
        let now_ts = Utc::now().timestamp();
        let ip_val: Option<String> = ip.map(|s| s.chars().take(45).collect());
        let ua_val: Option<String> = user_agent.map(|s| s.chars().take(500).collect());

        let sql = match backend {
            DatabaseBackend::MySql => {
                "INSERT INTO sessions (id, user_id, ip_address, user_agent, payload, last_activity) VALUES (?, ?, ?, ?, ?, ?) ON DUPLICATE KEY UPDATE user_id = VALUES(user_id), ip_address = VALUES(ip_address), user_agent = VALUES(user_agent), payload = VALUES(payload), last_activity = VALUES(last_activity)"
            }
            _ => {
                "INSERT OR REPLACE INTO sessions (id, user_id, ip_address, user_agent, payload, last_activity) VALUES (?, ?, ?, ?, ?, ?)"
            }
        };

        self.db
            .execute(Statement::from_sql_and_values(
                backend,
                sql,
                [
                    data.id.clone().into(),
                    data.user_id.into(),
                    ip_val.into(),
                    ua_val.into(),
                    payload.into(),
                    now_ts.into(),
                ],
            ))
            .await?;
        Ok(())
    }

    async fn delete_by_id(&self, sid: &str) -> Result<(), sea_orm::DbErr> {
        let backend = self.db.get_database_backend();
        self.db
            .execute(Statement::from_sql_and_values(
                backend,
                "DELETE FROM sessions WHERE id = ?",
                [sid.to_string().into()],
            ))
            .await?;
        Ok(())
    }
}
