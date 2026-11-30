use crate::{
    entities::user as user_ent,
    handlers::{client_ip_ua, load_session_and_user},
    state::AppState,
};
use askama::Template;
use axum::{
    Form,
    extract::State,
    http::{HeaderMap, HeaderValue, header},
    response::{IntoResponse, Redirect, Response},
};
use axum_extra::extract::CookieJar;
use chrono::Utc;
use core_auth::{
    SessionData, generate_recovery_codes, generate_totp_setup, verify_and_check_upgrade,
    verify_recovery_code, verify_totp_step,
};
use core_web::AppError;
use sea_orm::{ActiveModelTrait, ActiveValue::Set, ConnectionTrait, EntityTrait, Statement};
use serde::Deserialize;

#[derive(Template)]
#[template(path = "auth_2fa_challenge.html")]
struct ChallengeTemplate {
    csrf_token: String,
    flash_error: Option<String>,
}

#[derive(Template)]
#[template(path = "auth_2fa_setup.html")]
struct SetupTemplate {
    csrf_token: String,
    flash_error: Option<String>,
    enabled: bool,
    required: bool,
    recovery_count: usize,
    qr_base64_png: Option<String>,
    secret_base32: Option<String>,
    setup_token: Option<String>,
}

#[derive(Template)]
#[template(path = "auth_2fa_recovery.html")]
struct RecoveryTemplate {
    codes: Vec<String>,
}

#[derive(Deserialize)]
pub struct ChallengeForm {
    #[serde(rename = "_token")]
    pub csrf_token: Option<String>,
    pub code: String,
}

#[derive(Deserialize)]
pub struct SetupForm {
    #[serde(rename = "_token")]
    pub csrf_token: Option<String>,
    pub setup_token: String,
    pub current_password: String,
    pub code: String,
}

#[derive(Deserialize)]
pub struct DisableForm {
    #[serde(rename = "_token")]
    pub csrf_token: Option<String>,
    pub current_password: String,
    pub code: String,
}

fn render_template<T: Template>(template: &T) -> Result<Response, AppError> {
    Ok(axum::response::Html(template.render().map_err(AppError::internal)?).into_response())
}

async fn flash_redirect(
    state: &AppState,
    jar: CookieJar,
    mut session: SessionData,
    status: Option<String>,
    error: Option<String>,
    target: &str,
    headers: &HeaderMap,
) -> Response {
    session.flash_status = status;
    session.flash_error = error;
    let (ip, ua) = client_ip_ua(headers);
    let _ = state
        .sessions
        .save(&session, ip.as_deref(), ua.as_deref())
        .await;
    (
        jar.add(state.sessions.build_cookie(&session)),
        Redirect::to(target),
    )
        .into_response()
}

fn no_store(mut response: Response) -> Response {
    response
        .headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    response
}

fn csrf_valid(session: &SessionData, token: Option<&str>) -> bool {
    session.verify_csrf(token.unwrap_or(""))
}

fn positive_uid(id: i64) -> Result<u64, AppError> {
    u64::try_from(id).map_err(AppError::internal)
}

fn user_id(session: &SessionData) -> Result<i64, AppError> {
    let uid = session
        .user_id
        .ok_or_else(|| AppError::forbidden("Invalid 2FA session"))?;
    i64::try_from(uid).map_err(AppError::internal)
}

async fn admin_session(
    state: &AppState,
    jar: &CookieJar,
) -> Result<Option<(SessionData, user_ent::Model)>, AppError> {
    let (session, user, _, _) = load_session_and_user(state, jar).await?;
    Ok(user.filter(user_ent::Model::is_admin).map(|u| (session, u)))
}

pub async fn get_challenge(
    State(state): State<AppState>,
    jar: CookieJar,
) -> Result<Response, AppError> {
    let (mut session, is_new) = state
        .sessions
        .load_or_create(&jar)
        .await
        .map_err(AppError::internal)?;
    if session.is_authenticated() {
        return Ok(Redirect::to("/admin").into_response());
    }
    if !session.is_totp_challenge_current() {
        return Ok(Redirect::to("/login").into_response());
    }
    let error = session.flash_error.take();
    if error.is_some() {
        state
            .sessions
            .save(&session, None, None)
            .await
            .map_err(AppError::internal)?;
    }
    let response = render_template(&ChallengeTemplate {
        csrf_token: session.csrf_token.clone(),
        flash_error: error,
    })?;
    let response = if is_new {
        (jar.add(state.sessions.build_cookie(&session)), response).into_response()
    } else {
        response
    };
    Ok(no_store(response))
}

pub async fn post_challenge(
    State(state): State<AppState>,
    jar: CookieJar,
    headers: HeaderMap,
    Form(form): Form<ChallengeForm>,
) -> Result<Response, AppError> {
    let (session, _) = state
        .sessions
        .load_or_create(&jar)
        .await
        .map_err(AppError::internal)?;
    if !session.is_totp_challenge_current() {
        return Ok(Redirect::to("/login").into_response());
    }
    if !csrf_valid(&session, form.csrf_token.as_deref()) {
        return Err(AppError::forbidden("CSRF token mismatch"));
    }
    let uid = user_id(&session)?;
    let (ip, ua) = client_ip_ua(&headers);
    if !state.rate_limiter.allow(
        &format!("2fa:{uid}:{}", ip.as_deref().unwrap_or("unknown")),
        5,
    ) {
        return Ok(flash_redirect(
            &state,
            jar,
            session,
            None,
            Some("Terlalu banyak percobaan 2FA. Coba lagi dalam satu menit.".into()),
            "/login/2fa",
            &headers,
        )
        .await);
    }
    let Some(user) = user_ent::Entity::find_by_id(uid)
        .one(&state.db)
        .await
        .map_err(AppError::internal)?
    else {
        state
            .sessions
            .logout(&session.id)
            .await
            .map_err(AppError::internal)?;
        return Ok(Redirect::to("/login").into_response());
    };
    if !user.is_admin() || !user.totp_enabled {
        state
            .sessions
            .logout(&session.id)
            .await
            .map_err(AppError::internal)?;
        return Ok(Redirect::to("/login").into_response());
    }
    let mut verified = false;
    if let Some(encrypted) = user.totp_secret.as_deref()
        && let Ok(secret) = state.mfa_cipher.open(positive_uid(uid)?, encrypted)
        && let Some(step) =
            verify_totp_step(&secret, form.code.trim()).map_err(AppError::internal)?
        && let Ok(step) = i64::try_from(step)
    {
        let result = state.db.execute(Statement::from_sql_and_values(
            state.db.get_database_backend(),
            "UPDATE users SET totp_last_step = ? WHERE id = ? AND totp_enabled = 1 AND (totp_last_step IS NULL OR totp_last_step < ?)",
            [step.into(), uid.into(), step.into()],
        )).await.map_err(AppError::internal)?;
        verified = result.rows_affected() == 1;
    }
    if !verified
        && let Some(raw) = user.totp_recovery_codes.as_deref()
        && let Ok(mut digests) = serde_json::from_str::<Vec<String>>(raw)
        && let Some(index) = verify_recovery_code(form.code.trim(), &digests)
    {
        digests.remove(index);
        let next = serde_json::to_string(&digests).map_err(AppError::internal)?;
        let result = state.db.execute(Statement::from_sql_and_values(
            state.db.get_database_backend(),
            "UPDATE users SET totp_recovery_codes = ? WHERE id = ? AND totp_enabled = 1 AND totp_recovery_codes = ?",
            [next.into(), uid.into(), raw.to_string().into()],
        )).await.map_err(AppError::internal)?;
        verified = result.rows_affected() == 1;
    }
    if !verified {
        return Ok(flash_redirect(
            &state,
            jar,
            session,
            None,
            Some("Kode authenticator atau pemulihan tidak valid.".into()),
            "/login/2fa",
            &headers,
        )
        .await);
    }
    let completed = state
        .sessions
        .complete_totp_challenge(&session, false, ip.as_deref(), ua.as_deref())
        .await
        .map_err(AppError::internal)?;
    Ok((
        jar.add(state.sessions.build_cookie(&completed)),
        Redirect::to("/admin"),
    )
        .into_response())
}

pub async fn get_setup(
    State(state): State<AppState>,
    jar: CookieJar,
) -> Result<Response, AppError> {
    let Some((session, user)) = admin_session(&state, &jar).await? else {
        return Ok(Redirect::to("/login").into_response());
    };
    let recovery_count = user
        .totp_recovery_codes
        .as_deref()
        .and_then(|raw| serde_json::from_str::<Vec<String>>(raw).ok())
        .map_or(0, |codes| codes.len());
    let (qr_base64_png, secret_base32, setup_token) = if user.totp_enabled {
        (None, None, None)
    } else {
        let setup = generate_totp_setup("Read2Buy", &user.email).map_err(AppError::internal)?;
        let payload = format!("{}:{}", Utc::now().timestamp(), setup.secret_base32);
        let token = state
            .mfa_cipher
            .seal(positive_uid(user.id)?, &payload)
            .map_err(AppError::internal)?;
        (
            Some(setup.qr_base64_png),
            Some(setup.secret_base32),
            Some(token),
        )
    };
    Ok(no_store(render_template(&SetupTemplate {
        csrf_token: session.csrf_token,
        flash_error: None,
        enabled: user.totp_enabled,
        required: state.config.mfa_required_for_admin,
        recovery_count,
        qr_base64_png,
        secret_base32,
        setup_token,
    })?))
}

pub async fn post_setup(
    State(state): State<AppState>,
    jar: CookieJar,
    Form(form): Form<SetupForm>,
) -> Result<Response, AppError> {
    let Some((session, user)) = admin_session(&state, &jar).await? else {
        return Ok(Redirect::to("/login").into_response());
    };
    if !csrf_valid(&session, form.csrf_token.as_deref()) {
        return Err(AppError::forbidden("CSRF token mismatch"));
    }
    if user.totp_enabled {
        return Ok(Redirect::to("/admin/2fa").into_response());
    }
    let password_ok =
        verify_and_check_upgrade(&form.current_password, &user.password).is_ok_and(|v| v.valid);
    let payload = state
        .mfa_cipher
        .open(positive_uid(user.id)?, &form.setup_token)
        .ok();
    let setup = payload
        .as_deref()
        .and_then(|v| v.split_once(':'))
        .and_then(|(at, secret)| at.parse::<i64>().ok().map(|at| (at, secret)));
    let now = Utc::now().timestamp();
    let valid_setup =
        setup.filter(|(at, secret)| !secret.is_empty() && (0..=600).contains(&(now - *at)));
    let step = if password_ok {
        valid_setup
            .and_then(|(_, secret)| verify_totp_step(secret, form.code.trim()).ok().flatten())
    } else {
        None
    };
    let (Some(step), Some((_, secret))) = (step, valid_setup) else {
        return Ok(Redirect::to("/admin/2fa").into_response());
    };
    let encrypted = state
        .mfa_cipher
        .seal(positive_uid(user.id)?, secret)
        .map_err(AppError::internal)?;
    let codes = generate_recovery_codes(8);
    let display: Vec<String> = codes.iter().map(|(code, _)| code.clone()).collect();
    let digests: Vec<String> = codes.into_iter().map(|(_, digest)| digest).collect();
    let mut active: user_ent::ActiveModel = user.into();
    active.totp_secret = Set(Some(encrypted));
    active.totp_enabled = Set(true);
    active.totp_last_step = Set(Some(i64::try_from(step).map_err(AppError::internal)?));
    active.totp_recovery_codes = Set(Some(
        serde_json::to_string(&digests).map_err(AppError::internal)?,
    ));
    active.update(&state.db).await.map_err(AppError::internal)?;
    let completed = state
        .sessions
        .login_regenerate(
            &session,
            u64::try_from(user_id(&session)?).map_err(AppError::internal)?,
            session.remember,
            false,
            None,
            None,
        )
        .await
        .map_err(AppError::internal)?;
    let response = render_template(&RecoveryTemplate { codes: display })?;
    Ok(no_store(
        (jar.add(state.sessions.build_cookie(&completed)), response).into_response(),
    ))
}

pub async fn post_disable(
    State(state): State<AppState>,
    jar: CookieJar,
    Form(form): Form<DisableForm>,
) -> Result<Response, AppError> {
    let Some((session, user)) = admin_session(&state, &jar).await? else {
        return Ok(Redirect::to("/login").into_response());
    };
    if state.config.mfa_required_for_admin {
        return Err(AppError::forbidden("Administrator 2FA is required"));
    }
    if !csrf_valid(&session, form.csrf_token.as_deref()) {
        return Err(AppError::forbidden("CSRF token mismatch"));
    }
    let password_ok =
        verify_and_check_upgrade(&form.current_password, &user.password).is_ok_and(|v| v.valid);
    let uid = positive_uid(user.id)?;
    let totp_ok = user
        .totp_secret
        .as_deref()
        .and_then(|encrypted| state.mfa_cipher.open(uid, encrypted).ok())
        .and_then(|secret| verify_totp_step(&secret, form.code.trim()).ok().flatten())
        .and_then(|step| i64::try_from(step).ok())
        .is_some_and(|step| user.totp_last_step.is_none_or(|last| step > last));
    let recovery_ok = user
        .totp_recovery_codes
        .as_deref()
        .and_then(|raw| serde_json::from_str::<Vec<String>>(raw).ok())
        .is_some_and(|codes| verify_recovery_code(form.code.trim(), &codes).is_some());
    if !user.totp_enabled || !password_ok || (!totp_ok && !recovery_ok) {
        return Err(AppError::forbidden("2FA confirmation failed"));
    }
    let mut active: user_ent::ActiveModel = user.into();
    active.totp_secret = Set(None);
    active.totp_enabled = Set(false);
    active.totp_recovery_codes = Set(None);
    active.totp_last_step = Set(None);
    active.update(&state.db).await.map_err(AppError::internal)?;
    let completed = state
        .sessions
        .login_regenerate(&session, uid, session.remember, false, None, None)
        .await
        .map_err(AppError::internal)?;
    Ok((
        jar.add(state.sessions.build_cookie(&completed)),
        Redirect::to("/admin/2fa"),
    )
        .into_response())
}
