pub mod entities;
pub mod handlers;
pub mod services;
pub mod settings;
pub mod state;

use axum::{
    routing::{get, post},
    Router,
};
use core_web::apply_standard_layers;
use handlers::{admin, auth, mfa, portal, public};
use state::AppState;
use tower_http::services::{ServeDir, ServeFile};

pub fn build_router(state: AppState) -> Router {
    let static_root = state.runtime.static_root.clone();
    let storage_dir = ServeDir::new(&state.runtime.media_storage_dir);

    let app = Router::new()
        // Curated Showroom & Products
        .route("/", get(public::home))
        .route("/collections/{slug}", get(public::collection))
        .route("/products/{slug}", get(public::product_show))
        // Guides, Stories, Blog & Sitemap
        .route("/guides", get(public::guides_index))
        .route("/guides/{slug}", get(public::guide_show))
        .route("/stories", get(public::stories_index))
        .route("/stories/{slug}", get(public::story_show))
        .route("/blog", get(public::blog_index))
        .route("/blog/{slug}", get(public::blog_show))
        .route("/sitemap.xml", get(public::sitemap_xml))
        // Philosophy, Identity, Legal & Compliance
        .route("/curation-standards", get(public::curation_standards))
        .route("/standards", get(public::curation_standards))
        .route("/philosophy", get(public::philosophy))
        .route("/about", get(public::about))
        .route("/about-us", get(public::about))
        .route("/contact", get(public::contact))
        .route("/faq", get(public::faq))
        .route("/editorial-policy", get(public::editorial_policy))
        .route("/affiliate-disclosure", get(public::affiliate_disclosure))
        .route("/affiliate-transparency", get(public::affiliate_disclosure))
        .route("/disclaimer", get(public::disclaimer))
        .route("/privacy-policy", get(public::privacy_policy))
        .route("/terms", get(public::terms))
        // Outbound Affiliate Redirects
        .route("/out/{offer}", get(public::affiliate_redirect))
        .route("/affiliate-redirect/{offer}", get(public::affiliate_redirect))
        // Member Dashboard & Bookmarks
        .route("/dashboard", get(portal::dashboard))
        .route(
            "/bookmark/{id}",
            post(portal::bookmark_toggle).delete(portal::bookmark_destroy),
        )
        // Auth Routes
        .route("/login", get(auth::get_login).post(auth::post_login))
        .route("/login/2fa", get(mfa::get_challenge).post(mfa::post_challenge))
        .route("/admin/2fa", get(mfa::get_setup).post(mfa::post_setup))
        .route("/admin/2fa/disable", post(mfa::post_disable))
        .route("/register", get(auth::get_register).post(auth::post_register))
        .route(
            "/forgot-password",
            get(auth::get_forgot_password).post(auth::post_forgot_password),
        )
        .route("/reset-password/{token}", get(auth::get_reset_password))
        .route("/reset-password", post(auth::post_reset_password))
        .route("/logout", post(auth::post_logout))
        // Admin Back-Office (core-admin replacing Filament)
        .route("/admin", get(admin::admin_dashboard))
        .route("/admin/products", get(admin::admin_products_list))
        .route(
            "/admin/products/create",
            get(admin::admin_product_create).post(admin::admin_product_store),
        )
        .route(
            "/admin/products/{id}/edit",
            get(admin::admin_product_edit).post(admin::admin_product_update),
        )
        .route("/admin/products/{id}/delete", post(admin::admin_product_delete))
        .route("/admin/categories", get(admin::admin_categories_list))
        .route("/admin/contents", get(admin::admin_contents_list))
        .route("/admin/curation-scores", get(admin::admin_scores_list))
        .route("/admin/research-notes", get(admin::admin_notes_list))
        .route("/admin/affiliate-offers", get(admin::admin_offers_list))
        .route("/admin/affiliate-programs", get(admin::admin_programs_list))
        .route("/admin/outbound-clicks", get(admin::admin_clicks_list))
        .route(
            "/admin/customization",
            get(admin::admin_customization_get).post(admin::admin_customization_post),
        )
        .route(
            "/admin/tracking-scripts",
            get(admin::admin_tracking_get).post(admin::admin_tracking_post),
        )
        // Static Assets & Storage
        .nest_service("/storage", storage_dir)
        .nest_service("/build", ServeDir::new(static_root.join("build")))
        .nest_service("/images", ServeDir::new(static_root.join("images")))
        .route_service("/favicon.ico", ServeFile::new(static_root.join("favicon.ico")))
        .route_service("/robots.txt", ServeFile::new(static_root.join("robots.txt")))
        .with_state(state);

    apply_standard_layers(app, "read2buy")
}
