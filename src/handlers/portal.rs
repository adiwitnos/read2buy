use crate::{
    entities::{product, product_bookmark},
    handlers::{
        back_or, flash_redirect, load_session_and_user, make_nav, redirect_to, render_tpl, NavCtx,
    },
    services::catalog::{
        load_contents_by_type, load_published_products_hydrated, BookmarkItemVm, ContentVm,
        ProductVm,
    },
    state::AppState,
};
use askama::Template;
use axum::{
    extract::{Path, Query, State},
    http::{HeaderMap, StatusCode},
    response::Response,
    Form,
};
use axum_extra::extract::CookieJar;
use chrono::Utc;
use core_web::AppError;
use sea_orm::{ActiveModelTrait, ColumnTrait, EntityTrait, QueryFilter, QueryOrder, Set};
use serde::Deserialize;
use std::collections::HashMap;

#[derive(Deserialize, Default)]
pub struct DashboardQuery {
    pub tab: Option<String>,
}

#[derive(Template)]
#[template(path = "dashboard.html")]
struct DashboardTpl {
    nav: NavCtx,
    active_tab: String,
    bookmarks: Vec<BookmarkItemVm>,
    showroom_products: Vec<ProductVm>,
    guides: Vec<ContentVm>,
    stories: Vec<ContentVm>,
}

#[derive(Deserialize, Default)]
pub struct BookmarkForm {
    pub _token: Option<String>,
    pub _method: Option<String>,
    pub notes: Option<String>,
}

pub async fn dashboard(
    State(state): State<AppState>,
    jar: CookieJar,
    Query(q): Query<DashboardQuery>,
) -> Result<Response, AppError> {
    let (mut session, user_opt, bm_cnt, settings) = load_session_and_user(&state, &jar).await?;
    let Some(u) = user_opt else {
        return Ok(redirect_to(&state, &session, StatusCode::FOUND, "/login"));
    };

    let tab = match q.tab.as_deref().unwrap_or("bookmarks") {
        "showroom" => "showroom".to_string(),
        "guides" | "panduan" => "guides".to_string(),
        "stories" | "cerita" => "stories".to_string(),
        _ => "bookmarks".to_string(),
    };

    let store = load_published_products_hydrated(&state.db, Some(u.id))
        .await
        .map_err(|e| AppError::internal(format!("dashboard store: {e}")))?;

    let prod_map: HashMap<i64, ProductVm> = store.products.iter().cloned().map(|p| (p.id, p)).collect();
    let bm_rows = product_bookmark::Entity::find()
        .filter(product_bookmark::Column::UserId.eq(u.id))
        .order_by_desc(product_bookmark::Column::CreatedAt)
        .all(&state.db)
        .await
        .map_err(|e| AppError::internal(format!("load bookmarks: {e}")))?;

    let bookmarks: Vec<BookmarkItemVm> = bm_rows
        .into_iter()
        .filter_map(|b| {
            prod_map.get(&b.product_id).cloned().map(|p| BookmarkItemVm {
                id: b.id,
                notes: b.notes,
                created_short: b
                    .created_at
                    .map(|d| d.format("%b %d, %Y").to_string())
                    .unwrap_or_default(),
                product: p,
            })
        })
        .collect();

    let showroom_products = if tab == "showroom" { store.products } else { vec![] };
    let guides = if tab == "guides" {
        load_contents_by_type(&state.db, "guide", None, None).await.unwrap_or_default()
    } else {
        vec![]
    };
    let stories = if tab == "stories" {
        load_contents_by_type(&state.db, "story", None, None).await.unwrap_or_default()
    } else {
        vec![]
    };

    let nav = make_nav(
        &settings,
        &state,
        &session,
        Some(&u),
        bm_cnt,
        "Member Dashboard — Read2Buy.com",
        "Manage bookmarked curated products and explore guides.",
        "/dashboard",
        "",
        &tab,
    );

    render_tpl(
        &state,
        &mut session,
        DashboardTpl {
            nav,
            active_tab: tab,
            bookmarks,
            showroom_products,
            guides,
            stories,
        },
    )
    .await
}

pub async fn bookmark_toggle(
    State(state): State<AppState>,
    jar: CookieJar,
    headers: HeaderMap,
    Path(id): Path<i64>,
    Form(form): Form<BookmarkForm>,
) -> Result<Response, AppError> {
    if form
        ._method
        .as_deref()
        .is_some_and(|m| m.eq_ignore_ascii_case("DELETE"))
    {
        return delete_bookmark_inner(&state, &jar, id, form).await;
    }

    let (mut session, user_opt, _, _) = load_session_and_user(&state, &jar).await?;
    let Some(u) = user_opt else {
        return Ok(redirect_to(&state, &session, StatusCode::FOUND, "/login"));
    };
    if !session.verify_csrf(form._token.as_deref().unwrap_or("")) {
        return Err(AppError::forbidden("CSRF token mismatch."));
    }

    let Some(prod) = product::Entity::find_by_id(id)
        .one(&state.db)
        .await
        .map_err(|e| AppError::internal(format!("find product: {e}")))?
    else {
        return Err(AppError::not_found("Product not found."));
    };

    let existing = product_bookmark::Entity::find()
        .filter(product_bookmark::Column::UserId.eq(u.id))
        .filter(product_bookmark::Column::ProductId.eq(prod.id))
        .one(&state.db)
        .await
        .map_err(|e| AppError::internal(format!("find bookmark: {e}")))?;

    let msg = if let Some(b) = existing {
        product_bookmark::Entity::delete_by_id(b.id)
            .exec(&state.db)
            .await
            .map_err(|e| AppError::internal(format!("delete bookmark: {e}")))?;
        format!("Product \"{}\" was removed from your bookmarks.", prod.name)
    } else {
        let now = Utc::now();
        product_bookmark::ActiveModel {
            user_id: Set(u.id),
            product_id: Set(prod.id),
            notes: Set(form.notes.filter(|s| !s.trim().is_empty())),
            created_at: Set(Some(now)),
            updated_at: Set(Some(now)),
            ..Default::default()
        }
        .insert(&state.db)
        .await
        .map_err(|e| AppError::internal(format!("insert bookmark: {e}")))?;
        format!("Product \"{}\" was saved to your bookmarks.", prod.name)
    };

    let dest = back_or(&headers, "/dashboard");
    Ok(flash_redirect(&state, &mut session, &dest, Some(msg), None).await)
}

pub async fn bookmark_destroy(
    State(state): State<AppState>,
    jar: CookieJar,
    Path(bookmark_id): Path<i64>,
    Form(form): Form<BookmarkForm>,
) -> Result<Response, AppError> {
    delete_bookmark_inner(&state, &jar, bookmark_id, form).await
}

async fn delete_bookmark_inner(
    state: &AppState,
    jar: &CookieJar,
    bookmark_id: i64,
    form: BookmarkForm,
) -> Result<Response, AppError> {
    let (mut session, user_opt, _, _) = load_session_and_user(state, jar).await?;
    let Some(u) = user_opt else {
        return Ok(redirect_to(state, &session, StatusCode::FOUND, "/login"));
    };
    if !session.verify_csrf(form._token.as_deref().unwrap_or("")) {
        return Err(AppError::forbidden("CSRF token mismatch."));
    }

    let Some(bm) = product_bookmark::Entity::find_by_id(bookmark_id)
        .one(&state.db)
        .await
        .map_err(|e| AppError::internal(format!("find bookmark: {e}")))?
    else {
        return Err(AppError::not_found("Bookmark not found."));
    };
    if bm.user_id != u.id {
        return Err(AppError::forbidden("Unauthorized access to this bookmark."));
    }

    let prod_name = product::Entity::find_by_id(bm.product_id)
        .one(&state.db)
        .await
        .ok()
        .flatten()
        .map(|p| p.name)
        .unwrap_or_else(|| "Product".into());

    product_bookmark::Entity::delete_by_id(bm.id)
        .exec(&state.db)
        .await
        .map_err(|e| AppError::internal(format!("delete bookmark: {e}")))?;

    Ok(flash_redirect(
        state,
        &mut session,
        "/dashboard",
        Some(format!("Bookmark for \"{prod_name}\" was removed.")),
        None,
    )
    .await)
}
