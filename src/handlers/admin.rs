use crate::{
    entities::{
        affiliate_offer, affiliate_program, category, content, curation_score, outbound_click,
        product, research_note, user,
    },
    handlers::{attach_session_cookie, consume_flashes, load_session_and_user, redirect_to},
    settings::{load_site_settings, upsert_setting},
    state::AppState,
};
use axum::{
    extract::{Path, Query, State},
    http::StatusCode,
    response::{Html, IntoResponse, Response},
    Form,
};
use axum_extra::extract::CookieJar;
use chrono::Utc;
use core_admin::{
    render_form, render_layout, render_table, AdminColumn, AdminField, AdminFormTemplate,
    AdminLayoutTemplate, AdminNavItem, AdminRow, AdminRowAction, AdminRowLink, AdminStatCard,
    AdminTableTemplate,
};
use core_auth::SessionData;
use core_web::AppError;
use sea_orm::{
    ActiveModelTrait, ColumnTrait, EntityTrait, PaginatorTrait, QueryFilter, QueryOrder, Set,
};
use serde::Deserialize;
use std::collections::HashMap;

#[derive(Deserialize, Default)]
pub struct AdminQuery {
    pub q: Option<String>,
}

async fn require_admin(
    state: &AppState,
    jar: &CookieJar,
) -> Result<Result<(SessionData, user::Model), Response>, AppError> {
    let (session, u_opt, _, _) = load_session_and_user(state, jar).await?;
    let Some(u) = u_opt else {
        return Ok(Err(redirect_to(state, &session, StatusCode::FOUND, "/login")));
    };
    if !u.is_admin() {
        return Err(AppError::forbidden("Administrator access required."));
    }
    if state.config.mfa_required_for_admin && !u.totp_enabled {
        return Ok(Err(redirect_to(state, &session, StatusCode::FOUND, "/admin/2fa")));
    }
    Ok(Ok((session, u)))
}

fn admin_nav(active: &str) -> Vec<AdminNavItem> {
    vec![
        AdminNavItem { group: "Utama".into(), label: "Dashboard".into(), href: "/admin".into(), active: active == "dashboard", badge: None },
        AdminNavItem { group: "Akun".into(), label: "Keamanan 2FA".into(), href: "/admin/2fa".into(), active: active == "2fa", badge: None },
        AdminNavItem { group: "Kurasi & Produk".into(), label: "Products".into(), href: "/admin/products".into(), active: active == "products", badge: None },
        AdminNavItem { group: "Kurasi & Produk".into(), label: "Categories".into(), href: "/admin/categories".into(), active: active == "categories", badge: None },
        AdminNavItem { group: "Kurasi & Produk".into(), label: "Contents".into(), href: "/admin/contents".into(), active: active == "contents", badge: None },
        AdminNavItem { group: "Kurasi & Produk".into(), label: "Curation Scores".into(), href: "/admin/curation-scores".into(), active: active == "scores", badge: None },
        AdminNavItem { group: "Kurasi & Produk".into(), label: "Research Notes".into(), href: "/admin/research-notes".into(), active: active == "notes", badge: None },
        AdminNavItem { group: "Afiliasi".into(), label: "Affiliate Offers".into(), href: "/admin/affiliate-offers".into(), active: active == "offers", badge: None },
        AdminNavItem { group: "Afiliasi".into(), label: "Affiliate Programs".into(), href: "/admin/affiliate-programs".into(), active: active == "programs", badge: None },
        AdminNavItem { group: "Afiliasi".into(), label: "Outbound Clicks".into(), href: "/admin/outbound-clicks".into(), active: active == "clicks", badge: None },
        AdminNavItem { group: "Pengaturan".into(), label: "Site Customization".into(), href: "/admin/customization".into(), active: active == "customization", badge: None },
        AdminNavItem { group: "Pengaturan".into(), label: "Tracking Scripts".into(), href: "/admin/tracking-scripts".into(), active: active == "tracking", badge: None },
    ]
}

#[allow(clippy::too_many_arguments)]
async fn render_admin_page(
    state: &AppState,
    session: &mut SessionData,
    admin: &user::Model,
    active: &str,
    title: &str,
    subtitle: &str,
    stats: Vec<AdminStatCard>,
    create_cta: Option<(&str, &str)>,
    content_html: String,
) -> Result<Response, AppError> {
    let flash_status = session.flash_status.clone();
    consume_flashes(state, session).await;
    let html = render_layout(&AdminLayoutTemplate {
        site_name: "Read2Buy".into(),
        admin_email: admin.email.clone(),
        csrf_token: session.csrf_token.clone(),
        page_title: title.into(),
        page_subtitle: subtitle.into(),
        nav_items: admin_nav(active),
        stats,
        charts: vec![],
        create_cta: create_cta.map(|(l, h)| (l.to_string(), h.to_string())),
        header_actions: vec![],
        flash_status,
        content_html,
    })
    .map_err(|e| AppError::internal(format!("admin layout: {e}")))?;

    Ok(attach_session_cookie(Html(html).into_response(), state, session))
}

async fn flash_admin_redirect(
    state: &AppState,
    session: &mut SessionData,
    to: &str,
    msg: &str,
) -> Response {
    session.flash_status = Some(msg.to_string());
    let _ = state.sessions.save(session, None, None).await;
    redirect_to(state, session, StatusCode::FOUND, to)
}

pub async fn admin_dashboard(State(state): State<AppState>, jar: CookieJar) -> Result<Response, AppError> {
    let (mut session, admin) = match require_admin(&state, &jar).await? { Ok(v) => v, Err(r) => return Ok(r) };

    let prod_cnt = product::Entity::find().count(&state.db).await.unwrap_or(0);
    let cont_cnt = content::Entity::find().count(&state.db).await.unwrap_or(0);
    let offer_cnt = affiliate_offer::Entity::find().filter(affiliate_offer::Column::IsActive.eq(true)).count(&state.db).await.unwrap_or(0);
    let click_cnt = outbound_click::Entity::find().count(&state.db).await.unwrap_or(0);

    let stats = vec![
        AdminStatCard { label: "Curated Products".into(), value: prod_cnt.to_string(), hint: "Aktif di Showroom".into(), accent_class: "border-l-amber-500" },
        AdminStatCard { label: "Editorial Contents".into(), value: cont_cnt.to_string(), hint: "Guides / Stories / Blog".into(), accent_class: "border-l-emerald-500" },
        AdminStatCard { label: "Active Affiliate Offers".into(), value: offer_cnt.to_string(), hint: "Partner Terverifikasi".into(), accent_class: "border-l-indigo-500" },
        AdminStatCard { label: "Outbound Clicks".into(), value: click_cnt.to_string(), hint: "Total Referral Clicks".into(), accent_class: "border-l-rose-500" },
    ];

    render_admin_page(&state, &mut session, &admin, "dashboard", "Read2Buy Admin Desk", "Pengelolaan kurasi produk, panduan, affiliate offers, outbound telemetry, dan pengaturan situs.", stats, Some(("Tambah Produk", "/admin/products/create")), "<div class=\"rounded-xl border border-stone-200 bg-white p-6 text-sm text-stone-600\">Gunakan menu sidebar untuk mengelola seluruh katalog produk, skor kurasi, konten, penawaran afiliasi, dan analitik klik Read2Buy.</div>".into()).await
}

pub async fn admin_products_list(State(state): State<AppState>, jar: CookieJar, Query(q): Query<AdminQuery>) -> Result<Response, AppError> {
    let (mut session, admin) = match require_admin(&state, &jar).await? { Ok(v) => v, Err(r) => return Ok(r) };
    let items = product::Entity::find().order_by_desc(product::Column::Id).all(&state.db).await.map_err(|e| AppError::internal(e.to_string()))?;
    let search = q.q.unwrap_or_default();
    let sl = search.trim().to_lowercase();
    let rows = items.into_iter()
        .filter(|p| sl.is_empty() || p.name.to_lowercase().contains(&sl) || p.slug.to_lowercase().contains(&sl))
        .map(|p| AdminRow {
            cells: vec![p.id.to_string(), p.name, p.slug, p.brand.unwrap_or_default(), if p.is_active { "Active" } else { "Inactive" }.into()],
            links: vec![AdminRowLink { label: "Edit".into(), href: format!("/admin/products/{}/edit", p.id), btn_class: "bg-amber-50 text-amber-800 border border-amber-200" }],
            actions: vec![AdminRowAction { label: "Hapus".into(), action_url: format!("/admin/products/{}/delete", p.id), btn_class: "bg-rose-50 text-rose-700 border border-rose-200" }],
        }).collect();
    let table = render_table(&AdminTableTemplate {
        base_url: "/admin/products".into(), search_query: search, search_placeholder: "Cari produk...".into(), filters: vec![],
        columns: vec![AdminColumn::plain("ID"), AdminColumn::plain("Nama"), AdminColumn::plain("Slug"), AdminColumn::plain("Brand"), AdminColumn::plain("Status")],
        sort_by: "id".into(), sort_dir: "desc".into(), rows, csrf_token: session.csrf_token.clone(), pagination: None,
    }).map_err(|e| AppError::internal(e.to_string()))?;
    render_admin_page(&state, &mut session, &admin, "products", "Products", "Katalog produk terkurasi.", vec![], Some(("Tambah Produk", "/admin/products/create")), table).await
}

async fn product_form_fields(db: &sea_orm::DatabaseConnection, item: Option<&product::Model>) -> Vec<AdminField> {
    let cats = category::Entity::find().all(db).await.unwrap_or_default();
    let opts: Vec<(String, String)> = cats.into_iter().map(|c| (c.id.to_string(), c.name)).collect();
    let v = |f: fn(&product::Model) -> String, d: &str| item.map(f).unwrap_or_else(|| d.to_string());
    vec![
        AdminField::select("category_id", "Category", v(|p| p.category_id.to_string(), "1"), opts, true),
        AdminField::simple("name", "Product Name", "text", v(|p| p.name.clone(), ""), true),
        AdminField::simple("slug", "Slug", "text", v(|p| p.slug.clone(), ""), true),
        AdminField::simple("brand", "Brand", "text", item.and_then(|p| p.brand.clone()).unwrap_or_default(), false),
        AdminField::simple("tagline", "Tagline", "text", item.and_then(|p| p.tagline.clone()).unwrap_or_default(), false),
        AdminField::simple("summary", "Summary", "textarea", item.and_then(|p| p.summary.clone()).unwrap_or_default(), false),
        AdminField::simple("primary_image", "Primary Image URL", "text", item.and_then(|p| p.primary_image.clone()).unwrap_or_default(), false),
        AdminField::select("is_active", "Published Status", if item.map(|p| p.is_active).unwrap_or(true) { "1" } else { "0" }, vec![("1".into(), "Active".into()), ("0".into(), "Draft".into())], true),
    ]
}

pub async fn admin_product_create(State(state): State<AppState>, jar: CookieJar) -> Result<Response, AppError> {
    let (mut session, admin) = match require_admin(&state, &jar).await? { Ok(v) => v, Err(r) => return Ok(r) };
    let form_html = render_form(&AdminFormTemplate {
        action_url: "/admin/products/create".into(), csrf_token: session.csrf_token.clone(), cancel_href: Some("/admin/products".into()),
        submit_label: "Simpan Produk".into(), tabs: vec![], fields: product_form_fields(&state.db, None).await,
    }).map_err(|e| AppError::internal(e.to_string()))?;
    render_admin_page(&state, &mut session, &admin, "products", "Tambah Produk", "", vec![], None, form_html).await
}

#[derive(Deserialize)]
pub struct ProductPayload {
    pub _token: Option<String>,
    pub category_id: i64,
    pub name: String,
    pub slug: String,
    pub brand: Option<String>,
    pub tagline: Option<String>,
    pub summary: Option<String>,
    pub primary_image: Option<String>,
    pub is_active: String,
}

pub async fn admin_product_store(State(state): State<AppState>, jar: CookieJar, Form(form): Form<ProductPayload>) -> Result<Response, AppError> {
    let (mut session, _) = match require_admin(&state, &jar).await? { Ok(v) => v, Err(r) => return Ok(r) };
    if !session.verify_csrf(form._token.as_deref().unwrap_or("")) { return Err(AppError::forbidden("CSRF token mismatch.")); }
    let now = Utc::now();
    let active = form.is_active == "1";
    product::ActiveModel {
        category_id: Set(form.category_id), collection_id: Set(None), name: Set(form.name.trim().to_string()), slug: Set(form.slug.trim().to_string()),
        brand: Set(form.brand.filter(|s| !s.trim().is_empty())), tagline: Set(form.tagline.filter(|s| !s.trim().is_empty())),
        summary: Set(form.summary.filter(|s| !s.trim().is_empty())), primary_image: Set(form.primary_image.filter(|s| !s.trim().is_empty())),
        is_featured: Set(false), is_active: Set(active), published_at: Set(if active { Some(now) } else { None }),
        created_at: Set(Some(now)), updated_at: Set(Some(now)), ..Default::default()
    }.insert(&state.db).await.map_err(|e| AppError::internal(e.to_string()))?;
    Ok(flash_admin_redirect(&state, &mut session, "/admin/products", "Produk berhasil ditambahkan.").await)
}

pub async fn admin_product_edit(State(state): State<AppState>, jar: CookieJar, Path(id): Path<i64>) -> Result<Response, AppError> {
    let (mut session, admin) = match require_admin(&state, &jar).await? { Ok(v) => v, Err(r) => return Ok(r) };
    let Some(item) = product::Entity::find_by_id(id).one(&state.db).await.map_err(|e| AppError::internal(e.to_string()))? else { return Err(AppError::not_found("Product not found.")); };
    let form_html = render_form(&AdminFormTemplate {
        action_url: format!("/admin/products/{}/edit", id), csrf_token: session.csrf_token.clone(), cancel_href: Some("/admin/products".into()),
        submit_label: "Perbarui Produk".into(), tabs: vec![], fields: product_form_fields(&state.db, Some(&item)).await,
    }).map_err(|e| AppError::internal(e.to_string()))?;
    render_admin_page(&state, &mut session, &admin, "products", "Edit Produk", &item.name, vec![], None, form_html).await
}

pub async fn admin_product_update(State(state): State<AppState>, jar: CookieJar, Path(id): Path<i64>, Form(form): Form<ProductPayload>) -> Result<Response, AppError> {
    let (mut session, _) = match require_admin(&state, &jar).await? { Ok(v) => v, Err(r) => return Ok(r) };
    if !session.verify_csrf(form._token.as_deref().unwrap_or("")) { return Err(AppError::forbidden("CSRF token mismatch.")); }
    let Some(item) = product::Entity::find_by_id(id).one(&state.db).await.map_err(|e| AppError::internal(e.to_string()))? else { return Err(AppError::not_found("Product not found.")); };
    let active = form.is_active == "1";
    let pub_at = if active { item.published_at.or_else(|| Some(Utc::now())) } else { None };
    let mut am: product::ActiveModel = item.into();
    am.category_id = Set(form.category_id);
    am.name = Set(form.name.trim().to_string());
    am.slug = Set(form.slug.trim().to_string());
    am.brand = Set(form.brand.filter(|s| !s.trim().is_empty()));
    am.tagline = Set(form.tagline.filter(|s| !s.trim().is_empty()));
    am.summary = Set(form.summary.filter(|s| !s.trim().is_empty()));
    am.primary_image = Set(form.primary_image.filter(|s| !s.trim().is_empty()));
    am.is_active = Set(active);
    am.published_at = Set(pub_at);
    am.updated_at = Set(Some(Utc::now()));
    am.update(&state.db).await.map_err(|e| AppError::internal(e.to_string()))?;
    Ok(flash_admin_redirect(&state, &mut session, "/admin/products", "Produk berhasil diperbarui.").await)
}

#[derive(Deserialize)]
pub struct CsrfForm { pub _token: Option<String> }

pub async fn admin_product_delete(State(state): State<AppState>, jar: CookieJar, Path(id): Path<i64>, Form(form): Form<CsrfForm>) -> Result<Response, AppError> {
    let (mut session, _) = match require_admin(&state, &jar).await? { Ok(v) => v, Err(r) => return Ok(r) };
    if !session.verify_csrf(form._token.as_deref().unwrap_or("")) { return Err(AppError::forbidden("CSRF token mismatch.")); }
    let _ = product::Entity::delete_by_id(id).exec(&state.db).await;
    Ok(flash_admin_redirect(&state, &mut session, "/admin/products", "Produk berhasil dihapus.").await)
}

pub async fn admin_categories_list(State(state): State<AppState>, jar: CookieJar) -> Result<Response, AppError> {
    let (mut session, admin) = match require_admin(&state, &jar).await? { Ok(v) => v, Err(r) => return Ok(r) };
    let rows = category::Entity::find().order_by_asc(category::Column::SortOrder).all(&state.db).await.unwrap_or_default().into_iter().map(|c| AdminRow {
        cells: vec![c.id.to_string(), c.name, c.slug, if c.is_active { "Active" } else { "Inactive" }.into()],
        links: vec![], actions: vec![],
    }).collect();
    let table = render_table(&AdminTableTemplate {
        base_url: "/admin/categories".into(), search_query: "".into(), search_placeholder: "Cari kategori...".into(), filters: vec![],
        columns: vec![AdminColumn::plain("ID"), AdminColumn::plain("Kategori"), AdminColumn::plain("Slug"), AdminColumn::plain("Status")],
        sort_by: "id".into(), sort_dir: "asc".into(), rows, csrf_token: session.csrf_token.clone(), pagination: None,
    }).map_err(|e| AppError::internal(e.to_string()))?;
    render_admin_page(&state, &mut session, &admin, "categories", "Categories", "", vec![], None, table).await
}

pub async fn admin_contents_list(State(state): State<AppState>, jar: CookieJar) -> Result<Response, AppError> {
    let (mut session, admin) = match require_admin(&state, &jar).await? { Ok(v) => v, Err(r) => return Ok(r) };
    let rows = content::Entity::find().order_by_desc(content::Column::Id).all(&state.db).await.unwrap_or_default().into_iter().map(|c| AdminRow {
        cells: vec![c.id.to_string(), c.content_type, c.title, c.slug, c.status],
        links: vec![], actions: vec![],
    }).collect();
    let table = render_table(&AdminTableTemplate {
        base_url: "/admin/contents".into(), search_query: "".into(), search_placeholder: "Cari konten...".into(), filters: vec![],
        columns: vec![AdminColumn::plain("ID"), AdminColumn::plain("Tipe"), AdminColumn::plain("Judul"), AdminColumn::plain("Slug"), AdminColumn::plain("Status")],
        sort_by: "id".into(), sort_dir: "desc".into(), rows, csrf_token: session.csrf_token.clone(), pagination: None,
    }).map_err(|e| AppError::internal(e.to_string()))?;
    render_admin_page(&state, &mut session, &admin, "contents", "Editorial Contents", "Guides, Stories & Blog", vec![], None, table).await
}

pub async fn admin_scores_list(State(state): State<AppState>, jar: CookieJar) -> Result<Response, AppError> {
    let (mut session, admin) = match require_admin(&state, &jar).await? { Ok(v) => v, Err(r) => return Ok(r) };
    let pmap: HashMap<i64, String> = product::Entity::find().all(&state.db).await.unwrap_or_default().into_iter().map(|p| (p.id, p.name)).collect();
    let rows = curation_score::Entity::find().all(&state.db).await.unwrap_or_default().into_iter().map(|s| AdminRow {
        cells: vec![s.id.to_string(), pmap.get(&s.product_id).cloned().unwrap_or_default(), s.overall_score.to_string(), s.evaluation_method],
        links: vec![], actions: vec![],
    }).collect();
    let table = render_table(&AdminTableTemplate {
        base_url: "/admin/curation-scores".into(), search_query: "".into(), search_placeholder: "".into(), filters: vec![],
        columns: vec![AdminColumn::plain("ID"), AdminColumn::plain("Produk"), AdminColumn::plain("Overall"), AdminColumn::plain("Metode")],
        sort_by: "id".into(), sort_dir: "asc".into(), rows, csrf_token: session.csrf_token.clone(), pagination: None,
    }).map_err(|e| AppError::internal(e.to_string()))?;
    render_admin_page(&state, &mut session, &admin, "scores", "Curation Scores", "", vec![], None, table).await
}

pub async fn admin_notes_list(State(state): State<AppState>, jar: CookieJar) -> Result<Response, AppError> {
    let (mut session, admin) = match require_admin(&state, &jar).await? { Ok(v) => v, Err(r) => return Ok(r) };
    let pmap: HashMap<i64, String> = product::Entity::find().all(&state.db).await.unwrap_or_default().into_iter().map(|p| (p.id, p.name)).collect();
    let rows = research_note::Entity::find().all(&state.db).await.unwrap_or_default().into_iter().map(|n| AdminRow {
        cells: vec![n.id.to_string(), pmap.get(&n.product_id).cloned().unwrap_or_default(), n.method, n.evidence_strength],
        links: vec![], actions: vec![],
    }).collect();
    let table = render_table(&AdminTableTemplate {
        base_url: "/admin/research-notes".into(), search_query: "".into(), search_placeholder: "".into(), filters: vec![],
        columns: vec![AdminColumn::plain("ID"), AdminColumn::plain("Produk"), AdminColumn::plain("Metode"), AdminColumn::plain("Evidence")],
        sort_by: "id".into(), sort_dir: "asc".into(), rows, csrf_token: session.csrf_token.clone(), pagination: None,
    }).map_err(|e| AppError::internal(e.to_string()))?;
    render_admin_page(&state, &mut session, &admin, "notes", "Research Notes", "", vec![], None, table).await
}

pub async fn admin_offers_list(State(state): State<AppState>, jar: CookieJar) -> Result<Response, AppError> {
    let (mut session, admin) = match require_admin(&state, &jar).await? { Ok(v) => v, Err(r) => return Ok(r) };
    let pmap: HashMap<i64, String> = product::Entity::find().all(&state.db).await.unwrap_or_default().into_iter().map(|p| (p.id, p.name)).collect();
    let rows = affiliate_offer::Entity::find().all(&state.db).await.unwrap_or_default().into_iter().map(|o| AdminRow {
        cells: vec![o.id.to_string(), pmap.get(&o.product_id).cloned().unwrap_or_default(), o.seller_name.unwrap_or_default(), o.price.map(|d| d.to_string()).unwrap_or_else(|| "-".into()), if o.is_active { "Active" } else { "Inactive" }.into()],
        links: vec![], actions: vec![],
    }).collect();
    let table = render_table(&AdminTableTemplate {
        base_url: "/admin/affiliate-offers".into(), search_query: "".into(), search_placeholder: "".into(), filters: vec![],
        columns: vec![AdminColumn::plain("ID"), AdminColumn::plain("Produk"), AdminColumn::plain("Seller"), AdminColumn::plain("Harga"), AdminColumn::plain("Status")],
        sort_by: "id".into(), sort_dir: "asc".into(), rows, csrf_token: session.csrf_token.clone(), pagination: None,
    }).map_err(|e| AppError::internal(e.to_string()))?;
    render_admin_page(&state, &mut session, &admin, "offers", "Affiliate Offers", "", vec![], None, table).await
}

pub async fn admin_programs_list(State(state): State<AppState>, jar: CookieJar) -> Result<Response, AppError> {
    let (mut session, admin) = match require_admin(&state, &jar).await? { Ok(v) => v, Err(r) => return Ok(r) };
    let rows = affiliate_program::Entity::find().all(&state.db).await.unwrap_or_default().into_iter().map(|p| AdminRow {
        cells: vec![p.id.to_string(), p.name, p.network.unwrap_or_default(), p.status],
        links: vec![], actions: vec![],
    }).collect();
    let table = render_table(&AdminTableTemplate {
        base_url: "/admin/affiliate-programs".into(), search_query: "".into(), search_placeholder: "".into(), filters: vec![],
        columns: vec![AdminColumn::plain("ID"), AdminColumn::plain("Program"), AdminColumn::plain("Network"), AdminColumn::plain("Status")],
        sort_by: "id".into(), sort_dir: "asc".into(), rows, csrf_token: session.csrf_token.clone(), pagination: None,
    }).map_err(|e| AppError::internal(e.to_string()))?;
    render_admin_page(&state, &mut session, &admin, "programs", "Affiliate Programs", "", vec![], None, table).await
}

pub async fn admin_clicks_list(State(state): State<AppState>, jar: CookieJar) -> Result<Response, AppError> {
    let (mut session, admin) = match require_admin(&state, &jar).await? { Ok(v) => v, Err(r) => return Ok(r) };
    let rows = outbound_click::Entity::find().order_by_desc(outbound_click::Column::Id).all(&state.db).await.unwrap_or_default().into_iter().take(50).map(|c| AdminRow {
        cells: vec![c.id.to_string(), c.affiliate_offer_id.to_string(), c.platform, c.ip_address.unwrap_or_default(), c.created_at.map(|d| d.format("%Y-%m-%d %H:%M").to_string()).unwrap_or_default()],
        links: vec![], actions: vec![],
    }).collect();
    let table = render_table(&AdminTableTemplate {
        base_url: "/admin/outbound-clicks".into(), search_query: "".into(), search_placeholder: "".into(), filters: vec![],
        columns: vec![AdminColumn::plain("ID"), AdminColumn::plain("Offer ID"), AdminColumn::plain("Platform"), AdminColumn::plain("IP"), AdminColumn::plain("Timestamp")],
        sort_by: "id".into(), sort_dir: "desc".into(), rows, csrf_token: session.csrf_token.clone(), pagination: None,
    }).map_err(|e| AppError::internal(e.to_string()))?;
    render_admin_page(&state, &mut session, &admin, "clicks", "Outbound Clicks (50 Terbaru)", "", vec![], None, table).await
}

pub async fn admin_customization_get(State(state): State<AppState>, jar: CookieJar) -> Result<Response, AppError> {
    let (mut session, admin) = match require_admin(&state, &jar).await? { Ok(v) => v, Err(r) => return Ok(r) };
    let s = load_site_settings(&state.db).await;
    let form_html = render_form(&AdminFormTemplate {
        action_url: "/admin/customization".into(), csrf_token: session.csrf_token.clone(), cancel_href: Some("/admin".into()),
        submit_label: "Simpan Pengaturan".into(), tabs: vec![],
        fields: vec![
            AdminField::simple("site_name", "Site Name", "text", s.site_name, true),
            AdminField::simple("site_slogan", "Site Slogan", "text", s.site_slogan, true),
            AdminField::simple("hero_headline", "Hero Headline", "text", s.hero_headline, true),
            AdminField::simple("hero_description", "Hero Description", "textarea", s.hero_description, true),
            AdminField::simple("contact_email", "Contact Email", "text", s.contact_email, true),
            AdminField::simple("contact_whatsapp", "Contact WhatsApp", "text", s.contact_whatsapp, false),
            AdminField::simple("editorial_statement", "Editorial Statement", "textarea", s.editorial_statement, false),
        ],
    }).map_err(|e| AppError::internal(e.to_string()))?;
    render_admin_page(&state, &mut session, &admin, "customization", "Site Customization", "", vec![], None, form_html).await
}

#[derive(Deserialize)]
pub struct CustomizationPayload {
    pub _token: Option<String>,
    pub site_name: String,
    pub site_slogan: String,
    pub hero_headline: String,
    pub hero_description: String,
    pub contact_email: String,
    pub contact_whatsapp: Option<String>,
    pub editorial_statement: Option<String>,
}

pub async fn admin_customization_post(State(state): State<AppState>, jar: CookieJar, Form(form): Form<CustomizationPayload>) -> Result<Response, AppError> {
    let (mut session, _) = match require_admin(&state, &jar).await? { Ok(v) => v, Err(r) => return Ok(r) };
    if !session.verify_csrf(form._token.as_deref().unwrap_or("")) { return Err(AppError::forbidden("CSRF token mismatch.")); }
    let _ = upsert_setting(&state.db, "site_name", &form.site_name, "branding").await;
    let _ = upsert_setting(&state.db, "site_slogan", &form.site_slogan, "branding").await;
    let _ = upsert_setting(&state.db, "hero_headline", &form.hero_headline, "branding").await;
    let _ = upsert_setting(&state.db, "hero_description", &form.hero_description, "branding").await;
    let _ = upsert_setting(&state.db, "contact_email", &form.contact_email, "general").await;
    let _ = upsert_setting(&state.db, "contact_whatsapp", form.contact_whatsapp.as_deref().unwrap_or(""), "general").await;
    let _ = upsert_setting(&state.db, "editorial_statement", form.editorial_statement.as_deref().unwrap_or(""), "general").await;
    Ok(flash_admin_redirect(&state, &mut session, "/admin/customization", "Site Customizations Saved Successfully").await)
}

pub async fn admin_tracking_get(State(state): State<AppState>, jar: CookieJar) -> Result<Response, AppError> {
    let (mut session, admin) = match require_admin(&state, &jar).await? { Ok(v) => v, Err(r) => return Ok(r) };
    let s = load_site_settings(&state.db).await;
    let form_html = render_form(&AdminFormTemplate {
        action_url: "/admin/tracking-scripts".into(), csrf_token: session.csrf_token.clone(), cancel_href: Some("/admin".into()),
        submit_label: "Simpan Tracking Scripts".into(), tabs: vec![],
        fields: vec![
            AdminField::simple("tracking_ga_id", "Google Analytics ID (GA4)", "text", s.ga_id, false),
            AdminField::simple("tracking_meta_pixel_id", "Meta Pixel ID", "text", s.meta_pixel_id, false),
            AdminField::simple("tracking_gtm_id", "Google Tag Manager ID", "text", s.gtm_id, false),
            AdminField::simple("tracking_custom_head", "Custom Head Scripts", "textarea", s.custom_head, false),
            AdminField::simple("tracking_custom_body", "Custom Body Scripts", "textarea", s.custom_body, false),
        ],
    }).map_err(|e| AppError::internal(e.to_string()))?;
    render_admin_page(&state, &mut session, &admin, "tracking", "Tracking & Analytics Scripts", "", vec![], None, form_html).await
}

#[derive(Deserialize)]
pub struct TrackingPayload {
    pub _token: Option<String>,
    pub tracking_ga_id: Option<String>,
    pub tracking_meta_pixel_id: Option<String>,
    pub tracking_gtm_id: Option<String>,
    pub tracking_custom_head: Option<String>,
    pub tracking_custom_body: Option<String>,
}

pub async fn admin_tracking_post(State(state): State<AppState>, jar: CookieJar, Form(form): Form<TrackingPayload>) -> Result<Response, AppError> {
    let (mut session, _) = match require_admin(&state, &jar).await? { Ok(v) => v, Err(r) => return Ok(r) };
    if !session.verify_csrf(form._token.as_deref().unwrap_or("")) { return Err(AppError::forbidden("CSRF token mismatch.")); }
    let _ = upsert_setting(&state.db, "tracking_ga_id", form.tracking_ga_id.as_deref().unwrap_or(""), "tracking").await;
    let _ = upsert_setting(&state.db, "tracking_meta_pixel_id", form.tracking_meta_pixel_id.as_deref().unwrap_or(""), "tracking").await;
    let _ = upsert_setting(&state.db, "tracking_gtm_id", form.tracking_gtm_id.as_deref().unwrap_or(""), "tracking").await;
    let _ = upsert_setting(&state.db, "tracking_custom_head", form.tracking_custom_head.as_deref().unwrap_or(""), "tracking").await;
    let _ = upsert_setting(&state.db, "tracking_custom_body", form.tracking_custom_body.as_deref().unwrap_or(""), "tracking").await;
    Ok(flash_admin_redirect(&state, &mut session, "/admin/tracking-scripts", "Tracking & Analytics Scripts Saved Successfully").await)
}
