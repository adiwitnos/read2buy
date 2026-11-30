pub mod admin;
pub mod auth;
pub mod mfa;
pub mod portal;
pub mod public;

use crate::{
    entities::{product_bookmark, user},
    settings::{load_site_settings, SiteSettings},
    state::AppState,
};
use askama::Template;
use axum::{
    http::{header, HeaderMap, HeaderValue, StatusCode},
    response::{Html, IntoResponse, Response},
};
use axum_extra::extract::CookieJar;
use chrono::Datelike;
use core_auth::SessionData;
use core_web::AppError;
use sea_orm::{ColumnTrait, EntityTrait, PaginatorTrait, QueryFilter};

#[derive(Clone, Debug)]
pub struct NavCtx {
    pub site_name: String,
    pub site_slogan: String,
    pub page_title: String,
    pub meta_description: String,
    pub og_type: &'static str,
    pub canonical_url: String,
    pub og_image: Option<String>,
    pub ga_id: String,
    pub meta_pixel_id: String,
    pub gtm_id: String,
    pub custom_head: String,
    pub custom_body: String,
    pub css_asset: String,
    pub js_asset: String,
    pub fonts_css_asset: String,
    pub turnstile_site_key: String,
    pub csrf_token: String,
    pub search_query: String,
    pub auth_user_id: Option<i64>,
    pub auth_user_name: String,
    pub auth_user_email: String,
    pub auth_initial: String,
    pub auth_is_admin: bool,
    pub auth_bookmark_count: u64,
    pub active_nav: String,
    pub flash_status: Option<String>,
    pub flash_error: Option<String>,
    pub current_year: i32,
}

#[allow(clippy::too_many_arguments)]
pub fn make_nav(
    settings: &SiteSettings,
    state: &AppState,
    session: &SessionData,
    u: Option<&user::Model>,
    bookmark_count: u64,
    page_title: &str,
    meta_description: &str,
    path: &str,
    search_query: &str,
    active_nav: &str,
) -> NavCtx {
    let base = state.config.app_url.trim_end_matches('/');
    let canonical_url = if path.is_empty() {
        String::new()
    } else if path == "/" {
        format!("{base}/")
    } else {
        format!("{base}{path}")
    };
    let name = u.map(|x| x.name.clone()).unwrap_or_default();
    let initial = name
        .chars()
        .next()
        .map(|c| c.to_uppercase().to_string())
        .unwrap_or_else(|| "R".into());
    NavCtx {
        site_name: settings.site_name.clone(),
        site_slogan: settings.site_slogan.clone(),
        page_title: page_title.to_string(),
        meta_description: meta_description.to_string(),
        og_type: "website",
        canonical_url,
        og_image: None,
        ga_id: settings.ga_id.clone(),
        meta_pixel_id: settings.meta_pixel_id.clone(),
        gtm_id: settings.gtm_id.clone(),
        custom_head: settings.custom_head.clone(),
        custom_body: settings.custom_body.clone(),
        css_asset: state.runtime.css_asset.clone(),
        js_asset: state.runtime.js_asset.clone(),
        fonts_css_asset: state.runtime.fonts_css_asset.clone(),
        turnstile_site_key: state.runtime.turnstile_site_key.clone(),
        csrf_token: session.csrf_token.clone(),
        search_query: search_query.to_string(),
        auth_user_id: u.map(|x| x.id),
        auth_user_name: name,
        auth_user_email: u.map(|x| x.email.clone()).unwrap_or_default(),
        auth_initial: initial,
        auth_is_admin: u.map(|x| x.is_admin()).unwrap_or(false),
        auth_bookmark_count: bookmark_count,
        active_nav: active_nav.to_string(),
        flash_status: session.flash_status.clone(),
        flash_error: session.flash_error.clone(),
        current_year: chrono::Utc::now().year(),
    }
}

pub async fn load_session_and_user(
    state: &AppState,
    jar: &CookieJar,
) -> Result<(SessionData, Option<user::Model>, u64, SiteSettings), AppError> {
    let (session, _) = state
        .sessions
        .load_or_create(jar)
        .await
        .map_err(|e| AppError::internal(format!("session load: {e}")))?;

    let (u, bm_cnt) = if session.is_authenticated() {
        let uid = session.user_id.expect("authenticated session has user id");
        let uid = i64::try_from(uid).map_err(|_| AppError::internal("invalid session user id"))?;
        let usr = user::Entity::find_by_id(uid)
            .one(&state.db)
            .await
            .map_err(|e| AppError::internal(format!("user load: {e}")))?;
        let cnt = if usr.is_some() {
            product_bookmark::Entity::find()
                .filter(product_bookmark::Column::UserId.eq(uid))
                .count(&state.db)
                .await
                .unwrap_or(0)
        } else {
            0
        };
        (usr, cnt)
    } else {
        (None, 0)
    };

    let settings = load_site_settings(&state.db).await;
    Ok((session, u, bm_cnt, settings))
}

pub async fn consume_flashes(state: &AppState, session: &mut SessionData) {
    if session.flash_status.is_some() || session.flash_error.is_some() {
        session.flash_status = None;
        session.flash_error = None;
        let _ = state.sessions.save(session, None, None).await;
    }
}

pub fn attach_session_cookie(
    mut resp: Response,
    state: &AppState,
    session: &SessionData,
) -> Response {
    let cookie = state.sessions.build_cookie(session).to_string();
    if let Ok(hv) = HeaderValue::from_str(&cookie) {
        resp.headers_mut().append(header::SET_COOKIE, hv);
    }
    resp
}

pub async fn render_tpl<T: Template>(
    state: &AppState,
    session: &mut SessionData,
    tpl: T,
) -> Result<Response, AppError> {
    let body = tpl
        .render()
        .map_err(|e| AppError::internal(format!("template render: {e}")))?;
    consume_flashes(state, session).await;
    Ok(attach_session_cookie(Html(body).into_response(), state, session))
}

pub fn redirect_to(
    state: &AppState,
    session: &SessionData,
    status: StatusCode,
    to: &str,
) -> Response {
    let resp = Response::builder()
        .status(status)
        .header(header::LOCATION, to)
        .body(axum::body::Body::empty())
        .unwrap_or_else(|_| status.into_response());
    attach_session_cookie(resp, state, session)
}

pub async fn flash_redirect(
    state: &AppState,
    session: &mut SessionData,
    to: &str,
    status_msg: Option<String>,
    error_msg: Option<String>,
) -> Response {
    session.flash_status = status_msg;
    session.flash_error = error_msg;
    let _ = state.sessions.save(session, None, None).await;
    redirect_to(state, session, StatusCode::FOUND, to)
}

pub fn back_or(headers: &HeaderMap, fallback: &str) -> String {
    if let Some(rf) = headers.get(header::REFERER).and_then(|v| v.to_str().ok())
        && let Ok(uri) = rf.parse::<axum::http::Uri>()
        && let Some(pq) = uri.path_and_query()
    {
        return pq.as_str().to_string();
    }
    fallback.to_string()
}

pub fn client_ip_ua(headers: &HeaderMap) -> (Option<String>, Option<String>) {
    let ip = headers
        .get("x-forwarded-for")
        .or_else(|| headers.get("x-real-ip"))
        .and_then(|v| v.to_str().ok())
        .map(|s| s.split(',').next().unwrap_or("").trim().to_string())
        .filter(|s| !s.is_empty());
    let ua = headers
        .get(header::USER_AGENT)
        .and_then(|v| v.to_str().ok())
        .map(str::to_string);
    (ip, ua)
}
