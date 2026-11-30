use crate::{
    entities::{password_reset_token, user},
    handlers::{
        client_ip_ua, flash_redirect, load_session_and_user, make_nav, redirect_to, render_tpl,
        NavCtx,
    },
    state::AppState,
};
use askama::Template;
use axum::{
    extract::{Path, Query, State},
    http::{header, HeaderMap, HeaderValue, StatusCode},
    response::Response,
    Form,
};
use axum_extra::extract::CookieJar;
use chrono::Utc;
use core_auth::{
    generate_reset_token, hash_argon2, verify_and_check_upgrade, verify_reset_token,
};
use core_mail::EmailMessage;
use core_web::AppError;
use sea_orm::{ActiveModelTrait, ColumnTrait, EntityTrait, QueryFilter, Set};
use serde::Deserialize;

#[derive(Template)]
#[template(path = "auth_login.html")]
struct LoginTpl {
    nav: NavCtx,
    flash_status: Option<String>,
    flash_error: Option<String>,
    email_value: String,
}

#[derive(Template)]
#[template(path = "auth_register.html")]
struct RegisterTpl {
    nav: NavCtx,
    flash_error: Option<String>,
    name_value: String,
    email_value: String,
}

#[derive(Template)]
#[template(path = "auth_forgot.html")]
struct ForgotTpl {
    nav: NavCtx,
    flash_status: Option<String>,
    flash_error: Option<String>,
}

#[derive(Template)]
#[template(path = "auth_reset.html")]
struct ResetTpl {
    nav: NavCtx,
    flash_error: Option<String>,
    token: String,
    email: String,
}

#[derive(Deserialize)]
pub struct LoginForm {
    pub _token: Option<String>,
    pub email: String,
    pub password: String,
    pub remember: Option<String>,
    #[serde(rename = "cf-turnstile-response")]
    pub cf_turnstile_response: Option<String>,
    pub turnstile_token: Option<String>,
}

#[derive(Deserialize)]
pub struct RegisterForm {
    pub _token: Option<String>,
    pub name: String,
    pub email: String,
    pub password: String,
    pub password_confirmation: String,
    #[serde(rename = "cf-turnstile-response")]
    pub cf_turnstile_response: Option<String>,
    pub turnstile_token: Option<String>,
}

#[derive(Deserialize)]
pub struct ForgotForm {
    pub _token: Option<String>,
    pub email: String,
    #[serde(rename = "cf-turnstile-response")]
    pub cf_turnstile_response: Option<String>,
}

#[derive(Deserialize, Default)]
pub struct ResetQuery {
    pub email: Option<String>,
}

#[derive(Deserialize)]
pub struct ResetForm {
    pub _token: Option<String>,
    pub token: String,
    pub email: String,
    pub password: String,
    pub password_confirmation: String,
}

#[derive(Deserialize)]
pub struct LogoutForm {
    pub _token: Option<String>,
}

pub async fn get_login(State(state): State<AppState>, jar: CookieJar) -> Result<Response, AppError> {
    let (mut session, user, bm_cnt, settings) = load_session_and_user(&state, &jar).await?;
    if user.is_some() {
        return Ok(redirect_to(&state, &session, StatusCode::FOUND, "/"));
    }
    let nav = make_nav(&settings, &state, &session, None, bm_cnt, "Sign In — Read2Buy.com", "Sign in to Read2Buy.", "/login", "", "");
    let fs = session.flash_status.clone();
    let fe = session.flash_error.clone();
    render_tpl(&state, &mut session, LoginTpl { nav, flash_status: fs, flash_error: fe, email_value: String::new() }).await
}

pub async fn post_login(
    State(state): State<AppState>,
    jar: CookieJar,
    headers: HeaderMap,
    Form(form): Form<LoginForm>,
) -> Result<Response, AppError> {
    let (mut session, user, _, _) = load_session_and_user(&state, &jar).await?;
    if user.is_some() {
        return Ok(redirect_to(&state, &session, StatusCode::FOUND, "/"));
    }
    if !session.verify_csrf(form._token.as_deref().unwrap_or("")) {
        return Err(AppError::forbidden("CSRF token mismatch."));
    }

    let email = form.email.trim().to_lowercase();
    let (ip, ua) = client_ip_ua(&headers);
    let throttle_key = format!("login:{}|{}", email, ip.as_deref().unwrap_or("unknown"));
    if !state.rate_limiter.allow(&throttle_key, 5) {
        return Ok(flash_redirect(&state, &mut session, "/login", None, Some("Too many login attempts. Please wait 60 seconds.".into())).await);
    }

    let ts = form.cf_turnstile_response.as_deref().or(form.turnstile_token.as_deref());
    if let Err(msg) = state.turnstile.verify(ts, ip.as_deref()).await {
        return Ok(flash_redirect(&state, &mut session, "/login", None, Some(msg.into())).await);
    }

    let Some(u) = user::Entity::find().filter(user::Column::Email.eq(&email)).one(&state.db).await.map_err(|e| AppError::internal(e.to_string()))? else {
        return Ok(flash_redirect(&state, &mut session, "/login", None, Some("These credentials do not match our records.".into())).await);
    };

    let check = verify_and_check_upgrade(&form.password, &u.password).map_err(|e| AppError::internal(e.to_string()))?;
    if !check.valid {
        return Ok(flash_redirect(&state, &mut session, "/login", None, Some("These credentials do not match our records.".into())).await);
    }

    if check.needs_rehash
        && let Ok(nh) = hash_argon2(&form.password)
    {
        let mut am: user::ActiveModel = u.clone().into();
        am.password = Set(nh);
        am.updated_at = Set(Some(Utc::now()));
        let _ = am.update(&state.db).await;
    }

    let remember = matches!(form.remember.as_deref(), Some("1") | Some("on") | Some("true"));
    let uid = u64::try_from(u.id).map_err(|_| AppError::internal("invalid user id"))?;
    let new_sess = if u.is_admin() && u.totp_enabled {
        state.sessions.login_regenerate_pending_totp(
            &session, uid, remember, ip.as_deref(), ua.as_deref()
        ).await
    } else {
        state.sessions.login_regenerate(
            &session, uid, remember, !u.is_admin(), ip.as_deref(), ua.as_deref()
        ).await
    }.map_err(|e| AppError::internal(e.to_string()))?;
    let target = if u.is_admin() && u.totp_enabled {
        "/login/2fa"
    } else if u.is_admin() && state.config.mfa_required_for_admin {
        "/admin/2fa"
    } else if u.is_admin() {
        "/admin"
    } else {
        "/"
    };
    Ok(redirect_to(&state, &new_sess, StatusCode::FOUND, target))
}

pub async fn get_register(State(state): State<AppState>, jar: CookieJar) -> Result<Response, AppError> {
    let (mut session, user, bm_cnt, settings) = load_session_and_user(&state, &jar).await?;
    if user.is_some() {
        return Ok(redirect_to(&state, &session, StatusCode::FOUND, "/"));
    }
    let nav = make_nav(&settings, &state, &session, None, bm_cnt, "Register — Read2Buy.com", "Create a Read2Buy account.", "/register", "", "");
    let fe = session.flash_error.clone();
    render_tpl(&state, &mut session, RegisterTpl { nav, flash_error: fe, name_value: String::new(), email_value: String::new() }).await
}

pub async fn post_register(
    State(state): State<AppState>,
    jar: CookieJar,
    headers: HeaderMap,
    Form(form): Form<RegisterForm>,
) -> Result<Response, AppError> {
    let (mut session, user, _, _) = load_session_and_user(&state, &jar).await?;
    if user.is_some() {
        return Ok(redirect_to(&state, &session, StatusCode::FOUND, "/"));
    }
    if !session.verify_csrf(form._token.as_deref().unwrap_or("")) {
        return Err(AppError::forbidden("CSRF token mismatch."));
    }

    let name = form.name.trim().to_string();
    let email = form.email.trim().to_lowercase();
    if name.is_empty() || email.is_empty() || !email.contains('@') {
        return Ok(flash_redirect(&state, &mut session, "/register", None, Some("Please provide a valid name and email address.".into())).await);
    }
    if form.password.chars().count() < 8 || form.password != form.password_confirmation {
        return Ok(flash_redirect(&state, &mut session, "/register", None, Some("Password must be at least 8 characters and match confirmation.".into())).await);
    }

    let (ip, ua) = client_ip_ua(&headers);
    let ts = form.cf_turnstile_response.as_deref().or(form.turnstile_token.as_deref());
    if let Err(msg) = state.turnstile.verify(ts, ip.as_deref()).await {
        return Ok(flash_redirect(&state, &mut session, "/register", None, Some(msg.into())).await);
    }

    if user::Entity::find().filter(user::Column::Email.eq(&email)).one(&state.db).await.map_err(|e| AppError::internal(e.to_string()))?.is_some() {
        return Ok(flash_redirect(&state, &mut session, "/register", None, Some("The email has already been taken.".into())).await);
    }

    let pw_hash = hash_argon2(&form.password).map_err(|e| AppError::internal(e.to_string()))?;
    let now = Utc::now();
    let created = user::ActiveModel {
        name: Set(name),
        email: Set(email),
        role: Set("member".into()),
        email_verified_at: Set(None),
        password: Set(pw_hash),
        remember_token: Set(None),
        created_at: Set(Some(now)),
        updated_at: Set(Some(now)),
        ..Default::default()
    }
    .insert(&state.db)
    .await
    .map_err(|e| AppError::internal(e.to_string()))?;

    let new_sess = state
        .sessions
        .login_regenerate(&session, u64::try_from(created.id).map_err(|_| AppError::internal("invalid user id"))?, false, true, ip.as_deref(), ua.as_deref())
        .await
        .map_err(|e| AppError::internal(e.to_string()))?;

    Ok(redirect_to(&state, &new_sess, StatusCode::FOUND, "/"))
}

pub async fn get_forgot_password(State(state): State<AppState>, jar: CookieJar) -> Result<Response, AppError> {
    let (mut session, user, bm_cnt, settings) = load_session_and_user(&state, &jar).await?;
    if user.is_some() {
        return Ok(redirect_to(&state, &session, StatusCode::FOUND, "/"));
    }
    let nav = make_nav(&settings, &state, &session, None, bm_cnt, "Forgot Password — Read2Buy.com", "Reset your password.", "/forgot-password", "", "");
    let fs = session.flash_status.clone();
    let fe = session.flash_error.clone();
    render_tpl(&state, &mut session, ForgotTpl { nav, flash_status: fs, flash_error: fe }).await
}

pub async fn post_forgot_password(
    State(state): State<AppState>,
    jar: CookieJar,
    headers: HeaderMap,
    Form(form): Form<ForgotForm>,
) -> Result<Response, AppError> {
    let (mut session, user, _, _) = load_session_and_user(&state, &jar).await?;
    if user.is_some() {
        return Ok(redirect_to(&state, &session, StatusCode::FOUND, "/"));
    }
    if !session.verify_csrf(form._token.as_deref().unwrap_or("")) {
        return Err(AppError::forbidden("CSRF token mismatch."));
    }
    let email = form.email.trim().to_lowercase();
    let (ip, _) = client_ip_ua(&headers);
    if let Err(msg) = state.turnstile.verify(form.cf_turnstile_response.as_deref(), ip.as_deref()).await {
        return Ok(flash_redirect(&state, &mut session, "/forgot-password", None, Some(msg.into())).await);
    }

    if user::Entity::find().filter(user::Column::Email.eq(&email)).one(&state.db).await.map_err(|e| AppError::internal(e.to_string()))?.is_none() {
        return Ok(flash_redirect(&state, &mut session, "/forgot-password", None, Some("We can't find a user with that email address.".into())).await);
    }

    let (raw, digest) = generate_reset_token();
    let _ = password_reset_token::Entity::delete_by_id(&email).exec(&state.db).await;
    let _ = password_reset_token::ActiveModel {
        email: Set(email.clone()),
        token: Set(digest),
        created_at: Set(Some(Utc::now())),
    }
    .insert(&state.db)
    .await;

    let link = format!("{}/reset-password/{}?email={}", state.config.app_url.trim_end_matches('/'), raw, urlencoding::encode(&email));
    let _ = state.mailer.send(EmailMessage {
        to: email,
        subject: "Reset Password — Read2Buy.com".into(),
        html_body: format!("<p>Reset your Read2Buy password: <a href=\"{link}\">{link}</a></p>"),
        text_body: format!("Reset your Read2Buy password: {link}"),
    }).await;

    Ok(flash_redirect(&state, &mut session, "/forgot-password", Some("We have emailed your password reset link.".into()), None).await)
}

pub async fn get_reset_password(
    State(state): State<AppState>,
    jar: CookieJar,
    Path(token): Path<String>,
    Query(q): Query<ResetQuery>,
) -> Result<Response, AppError> {
    let (mut session, user, bm_cnt, settings) = load_session_and_user(&state, &jar).await?;
    if user.is_some() {
        return Ok(redirect_to(&state, &session, StatusCode::FOUND, "/"));
    }
    let nav = make_nav(&settings, &state, &session, None, bm_cnt, "Reset Password — Read2Buy.com", "Set new password.", "", "", "");
    let fe = session.flash_error.clone();
    render_tpl(&state, &mut session, ResetTpl { nav, flash_error: fe, token, email: q.email.unwrap_or_default() }).await
}

pub async fn post_reset_password(
    State(state): State<AppState>,
    jar: CookieJar,
    Form(form): Form<ResetForm>,
) -> Result<Response, AppError> {
    let (mut session, user, _, _) = load_session_and_user(&state, &jar).await?;
    if user.is_some() {
        return Ok(redirect_to(&state, &session, StatusCode::FOUND, "/"));
    }
    if !session.verify_csrf(form._token.as_deref().unwrap_or("")) {
        return Err(AppError::forbidden("CSRF token mismatch."));
    }
    let email = form.email.trim().to_lowercase();
    if form.password.chars().count() < 8 || form.password != form.password_confirmation {
        return Ok(flash_redirect(&state, &mut session, &format!("/reset-password/{}?email={}", form.token, urlencoding::encode(&email)), None, Some("Password must be at least 8 characters and match confirmation.".into())).await);
    }

    let rec = password_reset_token::Entity::find_by_id(&email).one(&state.db).await.map_err(|e| AppError::internal(e.to_string()))?;
    if !rec.as_ref().map(|r| verify_reset_token(&form.token, &r.token)).unwrap_or(false) {
        return Ok(flash_redirect(&state, &mut session, "/forgot-password", None, Some("This password reset token is invalid.".into())).await);
    }

    let Some(u) = user::Entity::find().filter(user::Column::Email.eq(&email)).one(&state.db).await.map_err(|e| AppError::internal(e.to_string()))? else {
        return Ok(flash_redirect(&state, &mut session, "/forgot-password", None, Some("User not found.".into())).await);
    };

    let mut am: user::ActiveModel = u.into();
    am.password = Set(hash_argon2(&form.password).map_err(|e| AppError::internal(e.to_string()))?);
    am.updated_at = Set(Some(Utc::now()));
    am.update(&state.db).await.map_err(|e| AppError::internal(e.to_string()))?;
    let _ = password_reset_token::Entity::delete_by_id(&email).exec(&state.db).await;

    Ok(flash_redirect(&state, &mut session, "/login", Some("Your password has been reset.".into()), None).await)
}

pub async fn post_logout(
    State(state): State<AppState>,
    jar: CookieJar,
    Form(form): Form<LogoutForm>,
) -> Result<Response, AppError> {
    let (session, _, _, _) = load_session_and_user(&state, &jar).await?;
    if !session.verify_csrf(form._token.as_deref().unwrap_or("")) {
        return Err(AppError::forbidden("CSRF token mismatch."));
    }
    let _ = state.sessions.logout(&session.id).await;
    let mut resp = Response::builder()
        .status(StatusCode::FOUND)
        .header(header::LOCATION, "/")
        .body(axum::body::Body::empty())
        .unwrap();
    let rm = state.sessions.build_removal_cookie().to_string();
    if let Ok(hv) = HeaderValue::from_str(&rm) {
        resp.headers_mut().append(header::SET_COOKIE, hv);
    }
    Ok(resp)
}
