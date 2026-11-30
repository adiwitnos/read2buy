use crate::{
    entities::{affiliate_offer, outbound_click, product},
    handlers::{
        client_ip_ua, flash_redirect, load_session_and_user, make_nav, redirect_to, render_tpl,
        NavCtx,
    },
    services::catalog::{
        build_comparison_table, load_contents_by_type, load_published_products_hydrated,
        tier_info, CategoryVm, CollectionVm, ComparisonTableVm, ContentVm, ProductVm,
    },
    state::AppState,
};
use askama::Template;
use axum::{
    extract::{Path, Query, State},
    http::{header, HeaderMap, HeaderName, HeaderValue, StatusCode},
    response::Response,
};
use axum_extra::extract::CookieJar;
use chrono::Utc;
use core_web::AppError;
use sea_orm::{ActiveModelTrait, EntityTrait, Set};
use serde::Deserialize;

#[derive(Deserialize, Default)]
pub struct HomeQuery {
    pub q: Option<String>,
    pub category: Option<String>,
    pub kategori: Option<String>,
}

#[derive(Template)]
#[template(path = "home.html")]
struct HomeTpl {
    nav: NavCtx,
    search_query: String,
    featured_story: Option<ContentVm>,
    latest_guides: Vec<ContentVm>,
    comparison: Option<ComparisonTableVm>,
    featured_collection: Option<CollectionVm>,
    curated_products: Vec<ProductVm>,
}

#[derive(Template)]
#[template(path = "collection.html")]
struct CollectionTpl {
    nav: NavCtx,
    col: CollectionVm,
    products: Vec<ProductVm>,
}

#[derive(Template)]
#[template(path = "product.html")]
struct ProductDetailTpl {
    nav: NavCtx,
    prod: ProductVm,
    related: Vec<ProductVm>,
    json_ld: String,
}

#[derive(Template)]
#[template(path = "content_index.html")]
struct ContentIndexTpl {
    nav: NavCtx,
    badge_label: &'static str,
    heading: &'static str,
    subtitle: &'static str,
    base_path: &'static str,
    cta_label: &'static str,
    items: Vec<ContentVm>,
}

pub struct TierCardVm {
    pub key: &'static str,
    pub label: &'static str,
    pub definition: &'static str,
    pub badge_classes: &'static str,
    pub products: Vec<ProductVm>,
}

#[derive(Template)]
#[template(path = "content_show.html")]
struct ContentShowTpl {
    nav: NavCtx,
    item: ContentVm,
    tiers: Vec<TierCardVm>,
    related: Vec<ContentVm>,
    base_path: &'static str,
    json_ld: Option<String>,
}

#[derive(Template)]
#[template(path = "legal_static.html")]
struct LegalStaticTpl {
    nav: NavCtx,
    badge: &'static str,
    title: &'static str,
    subtitle: &'static str,
    body_html: &'static str,
}

pub struct SitemapCatVm {
    pub loc: String,
    pub updated_at_atom: String,
}

#[derive(Template)]
#[template(path = "sitemap.xml")]
struct SitemapTpl {
    base_url: String,
    static_urls: Vec<String>,
    products: Vec<ProductVm>,
    contents: Vec<ContentVm>,
    categories: Vec<SitemapCatVm>,
}

pub async fn home(
    State(state): State<AppState>,
    jar: CookieJar,
    Query(q): Query<HomeQuery>,
) -> Result<Response, AppError> {
    let (mut session, user, bm_cnt, settings) = load_session_and_user(&state, &jar).await?;
    let search_query = q.q.as_deref().unwrap_or("").trim().to_string();
    let selected_cat = q
        .category
        .as_deref()
        .or(q.kategori.as_deref())
        .unwrap_or("")
        .trim();

    let store = load_published_products_hydrated(&state.db, user.as_ref().map(|u| u.id))
        .await
        .map_err(|e| AppError::internal(format!("load store: {e}")))?;

    let latest_guides = load_contents_by_type(&state.db, "guide", Some(3), None)
        .await
        .map_err(|e| AppError::internal(format!("load guides: {e}")))?;
    let latest_stories = load_contents_by_type(&state.db, "story", Some(2), None)
        .await
        .map_err(|e| AppError::internal(format!("load stories: {e}")))?;

    let curated_products: Vec<ProductVm> = if !search_query.is_empty() {
        let ql = search_query.to_lowercase();
        store
            .products
            .iter()
            .filter(|p| {
                p.name.to_lowercase().contains(&ql)
                    || p.brand.as_deref().map(|b| b.to_lowercase().contains(&ql)).unwrap_or(false)
                    || p.tagline.as_deref().map(|t| t.to_lowercase().contains(&ql)).unwrap_or(false)
                    || p.category_name.to_lowercase().contains(&ql)
            })
            .cloned()
            .collect()
    } else {
        store.products.iter().take(6).cloned().collect()
    };

    let comparison = build_comparison_table(&store, selected_cat);
    let featured_collection = store.collections.first().cloned();

    let nav = make_nav(
        &settings,
        &state,
        &session,
        user.as_ref(),
        bm_cnt,
        "Read2Buy — Read Deeper. Buy Smarter.",
        "Thoughtful product stories, verified technical audits, and honest trade-offs. Read before you buy.",
        "/",
        &search_query,
        "",
    );

    render_tpl(
        &state,
        &mut session,
        HomeTpl {
            nav,
            search_query,
            featured_story: latest_stories.into_iter().next(),
            latest_guides,
            comparison,
            featured_collection,
            curated_products,
        },
    )
    .await
}

pub async fn collection(
    State(state): State<AppState>,
    jar: CookieJar,
    Path(slug): Path<String>,
) -> Result<Response, AppError> {
    let (mut session, user, bm_cnt, settings) = load_session_and_user(&state, &jar).await?;
    let store = load_published_products_hydrated(&state.db, user.as_ref().map(|u| u.id))
        .await
        .map_err(|e| AppError::internal(format!("load collection: {e}")))?;

    let Some(col) = store.collections.iter().find(|c| c.slug == slug).cloned() else {
        return Err(AppError::not_found("Collection not found."));
    };
    let products: Vec<ProductVm> = store
        .products
        .into_iter()
        .filter(|p| p.collection_id == Some(col.id))
        .collect();

    let title = format!("{} — Editorial Collection | {}", col.name, settings.site_name);
    let desc = col
        .tagline
        .as_deref()
        .or(col.description.as_deref())
        .unwrap_or("Curated selection on Read2Buy.")
        .to_string();
    let nav = make_nav(
        &settings,
        &state,
        &session,
        user.as_ref(),
        bm_cnt,
        &title,
        &desc,
        &format!("/collections/{slug}"),
        "",
        "",
    );
    render_tpl(&state, &mut session, CollectionTpl { nav, col, products }).await
}

pub async fn product_show(
    State(state): State<AppState>,
    jar: CookieJar,
    Path(slug): Path<String>,
) -> Result<Response, AppError> {
    let (mut session, user, bm_cnt, settings) = load_session_and_user(&state, &jar).await?;
    let store = load_published_products_hydrated(&state.db, user.as_ref().map(|u| u.id))
        .await
        .map_err(|e| AppError::internal(format!("load product: {e}")))?;

    let Some(prod) = store.products.iter().find(|p| p.slug == slug).cloned() else {
        return Err(AppError::not_found("Product not found."));
    };

    let related: Vec<ProductVm> = store
        .products
        .iter()
        .filter(|p| {
            p.id != prod.id
                && (p.category_id == prod.category_id
                    || (prod.collection_id.is_some() && p.collection_id == prod.collection_id))
        })
        .take(3)
        .cloned()
        .collect();

    let base = state.config.app_url.trim_end_matches('/');
    let mut ld = serde_json::json!({
        "@context": "https://schema.org",
        "@type": "Product",
        "name": prod.name,
        "description": prod.summary.as_deref().or(prod.description.as_deref()).unwrap_or(""),
        "brand": {
            "@type": "Brand",
            "name": prod.brand.as_deref().unwrap_or("Independent Maker"),
        },
        "category": prod.category_name,
    });
    if let Some(img) = &prod.primary_image {
        ld["image"] = serde_json::json!([img]);
    }
    if let Some(off) = &prod.primary_offer {
        ld["offers"] = serde_json::json!({
            "@type": "Offer",
            "url": format!("{base}/out/{}", off.id),
            "priceCurrency": "USD",
            "price": off.price_num.unwrap_or(0.0),
            "availability": "https://schema.org/InStock",
            "seller": { "@type": "Organization", "name": off.seller_name },
        });
    }
    if let Some(sc) = &prod.score {
        ld["aggregateRating"] = serde_json::json!({
            "@type": "AggregateRating",
            "ratingValue": sc.overall_score,
            "bestRating": "10",
            "worstRating": "1",
            "ratingCount": 1,
            "reviewCount": 1,
        });
        ld["review"] = serde_json::json!({
            "@type": "Review",
            "reviewRating": { "@type": "Rating", "ratingValue": sc.overall_score, "bestRating": "10" },
            "author": { "@type": "Organization", "name": "The Read2Buy Editorial Desk" },
            "reviewBody": sc.verdict,
        });
    }

    let title = format!("{} — Editorial Curation | {}", prod.name, settings.site_name);
    let desc = prod
        .summary
        .as_deref()
        .or(prod.tagline.as_deref())
        .unwrap_or("Independent curation review.")
        .to_string();
    let mut nav = make_nav(
        &settings,
        &state,
        &session,
        user.as_ref(),
        bm_cnt,
        &title,
        &desc,
        &format!("/products/{slug}"),
        "",
        "",
    );
    nav.og_type = "product";
    nav.og_image = prod.primary_image.clone();

    render_tpl(
        &state,
        &mut session,
        ProductDetailTpl {
            nav,
            prod,
            related,
            json_ld: serde_json::to_string_pretty(&ld).unwrap_or_default(),
        },
    )
    .await
}

pub async fn guides_index(State(state): State<AppState>, jar: CookieJar) -> Result<Response, AppError> {
    let (mut session, user, bm_cnt, settings) = load_session_and_user(&state, &jar).await?;
    let items = load_contents_by_type(&state.db, "guide", None, None)
        .await
        .map_err(|e| AppError::internal(format!("guides index: {e}")))?;
    let nav = make_nav(
        &settings,
        &state,
        &session,
        user.as_ref(),
        bm_cnt,
        "Practical Buying Guides & Comparisons — Read2Buy",
        "Rational buying guides and comparisons grounded in independent research.",
        "/guides",
        "",
        "guides",
    );
    render_tpl(
        &state,
        &mut session,
        ContentIndexTpl {
            nav,
            badge_label: "Problem-Led Architecture",
            heading: "Practical Buying Guides",
            subtitle: "Clear, measured answers across Essentials, Select, and Signature tiers without exaggerated claims.",
            base_path: "/guides",
            cta_label: "Read Guide",
            items,
        },
    )
    .await
}

pub async fn stories_index(State(state): State<AppState>, jar: CookieJar) -> Result<Response, AppError> {
    let (mut session, user, bm_cnt, settings) = load_session_and_user(&state, &jar).await?;
    let items = load_contents_by_type(&state.db, "story", None, None)
        .await
        .map_err(|e| AppError::internal(format!("stories index: {e}")))?;
    let nav = make_nav(
        &settings,
        &state,
        &session,
        user.as_ref(),
        bm_cnt,
        "Consumer Stories & Narrative Case Studies — Read2Buy",
        "Human narrative case studies examining real-world workspaces and everyday setups.",
        "/stories",
        "",
        "stories",
    );
    render_tpl(
        &state,
        &mut session,
        ContentIndexTpl {
            nav,
            badge_label: "Story-Led Architecture",
            heading: "Consumer Stories & Case Studies",
            subtitle: "Functional case studies grounding product curation in everyday workflows.",
            base_path: "/stories",
            cta_label: "Read Story",
            items,
        },
    )
    .await
}

pub async fn blog_index(State(state): State<AppState>, jar: CookieJar) -> Result<Response, AppError> {
    let (mut session, user, bm_cnt, settings) = load_session_and_user(&state, &jar).await?;
    let items = load_contents_by_type(&state.db, "blog", None, None)
        .await
        .map_err(|e| AppError::internal(format!("blog index: {e}")))?;
    let nav = make_nav(
        &settings,
        &state,
        &session,
        user.as_ref(),
        bm_cnt,
        "Research Articles & Buying Insights — Read2Buy.com",
        "Deep research articles, specification breakdowns, and analytical guides.",
        "/blog",
        "",
        "",
    );
    render_tpl(
        &state,
        &mut session,
        ContentIndexTpl {
            nav,
            badge_label: "Research Articles & Knowledge Base",
            heading: "Rational Insights for Informed Purchasing Decisions",
            subtitle: "Curated independent research, specification deconstructions, and consumer trade-off analysis.",
            base_path: "/blog",
            cta_label: "Read Article",
            items,
        },
    )
    .await
}

async fn render_content_detail(
    state: AppState,
    jar: CookieJar,
    slug: String,
    content_type: &str,
    base_path: &'static str,
) -> Result<Response, AppError> {
    let (mut session, user, bm_cnt, settings) = load_session_and_user(&state, &jar).await?;
    let store = load_published_products_hydrated(&state.db, user.as_ref().map(|u| u.id))
        .await
        .map_err(|e| AppError::internal(format!("content store: {e}")))?;
    let all = load_contents_by_type(&state.db, content_type, None, Some(&store))
        .await
        .map_err(|e| AppError::internal(format!("content detail: {e}")))?;

    let Some(item) = all.iter().find(|c| c.slug == slug).cloned() else {
        return Err(AppError::not_found("Content not found."));
    };
    let related: Vec<ContentVm> = all.into_iter().filter(|c| c.id != item.id).take(3).collect();

    let mut tiers = Vec::new();
    if content_type == "guide" && !item.products.is_empty() {
        for key in ["essentials", "select", "signature"] {
            let (label, def, badge, _) = tier_info(key);
            let prods: Vec<ProductVm> = item
                .products
                .iter()
                .filter(|p| p.pivot_tier.as_deref() == Some(key))
                .cloned()
                .collect();
            tiers.push(TierCardVm {
                key,
                label,
                definition: def,
                badge_classes: badge,
                products: prods,
            });
        }
    }

    let json_ld = if content_type == "blog" {
        let base = state.config.app_url.trim_end_matches('/');
        Some(serde_json::to_string_pretty(&serde_json::json!({
            "@context": "https://schema.org",
            "@type": "Article",
            "headline": item.title,
            "description": item.excerpt.as_deref().or(item.meta_description.as_deref()).unwrap_or(""),
            "datePublished": item.published_iso,
            "dateModified": item.updated_iso,
            "mainEntityOfPage": { "@type": "WebPage", "@id": format!("{base}{base_path}/{slug}") },
            "publisher": { "@type": "Organization", "name": "Read2Buy.com", "url": format!("{base}/") },
            "author": { "@type": "Organization", "name": "Read2Buy Editorial Desk", "url": format!("{base}/curation-standards") },
        })).unwrap_or_default())
    } else {
        None
    };

    let title = format!(
        "{} — {}",
        item.meta_title.as_deref().unwrap_or(&item.title),
        settings.site_name
    );
    let desc = item
        .meta_description
        .as_deref()
        .or(item.excerpt.as_deref())
        .unwrap_or("Independent curation.")
        .to_string();
    let mut nav = make_nav(
        &settings,
        &state,
        &session,
        user.as_ref(),
        bm_cnt,
        &title,
        &desc,
        &format!("{base_path}/{slug}"),
        "",
        if content_type == "guide" { "guides" } else if content_type == "story" { "stories" } else { "" },
    );
    if content_type == "blog" {
        nav.og_type = "article";
    }

    render_tpl(
        &state,
        &mut session,
        ContentShowTpl {
            nav,
            item,
            tiers,
            related,
            base_path,
            json_ld,
        },
    )
    .await
}

pub async fn guide_show(State(s): State<AppState>, j: CookieJar, Path(slug): Path<String>) -> Result<Response, AppError> {
    render_content_detail(s, j, slug, "guide", "/guides").await
}
pub async fn story_show(State(s): State<AppState>, j: CookieJar, Path(slug): Path<String>) -> Result<Response, AppError> {
    render_content_detail(s, j, slug, "story", "/stories").await
}
pub async fn blog_show(State(s): State<AppState>, j: CookieJar, Path(slug): Path<String>) -> Result<Response, AppError> {
    render_content_detail(s, j, slug, "blog", "/blog").await
}

pub async fn affiliate_redirect(
    State(state): State<AppState>,
    jar: CookieJar,
    headers: HeaderMap,
    Path(offer_id): Path<i64>,
) -> Result<Response, AppError> {
    let (mut session, _, _, _) = load_session_and_user(&state, &jar).await?;
    let (ip, ua) = client_ip_ua(&headers);
    let rl_key = format!("out:{}", ip.as_deref().unwrap_or("unknown"));
    if !state.rate_limiter.allow(&rl_key, 60) {
        return Err(AppError::bad_request("Too many redirect requests."));
    }

    let Some(offer) = affiliate_offer::Entity::find_by_id(offer_id)
        .one(&state.db)
        .await
        .map_err(|e| AppError::internal(format!("find offer: {e}")))?
    else {
        return Err(AppError::not_found("Affiliate offer not found."));
    };

    let fallback_url = match product::Entity::find_by_id(offer.product_id).one(&state.db).await {
        Ok(Some(p)) => format!("/products/{}", p.slug),
        _ => "/".to_string(),
    };

    if !offer.is_active || offer.affiliate_url.trim().is_empty() {
        return Ok(flash_redirect(
            &state,
            &mut session,
            &fallback_url,
            None,
            Some("This offer is currently not active.".into()),
        )
        .await);
    }

    let valid_dest = offer.affiliate_url.starts_with("https://")
        || offer.affiliate_url.starts_with("http://");
    let has_host = offer
        .affiliate_url
        .split("://")
        .nth(1)
        .and_then(|s| s.split('/').next())
        .map(|h| !h.is_empty() && h.contains('.'))
        .unwrap_or(false);

    if !valid_dest || !has_host {
        return Ok(flash_redirect(
            &state,
            &mut session,
            &fallback_url,
            None,
            Some("Invalid merchant destination link.".into()),
        )
        .await);
    }

    let referer = headers
        .get(header::REFERER)
        .and_then(|v| v.to_str().ok())
        .map(|s| s.chars().take(500).collect::<String>());
    let now = Utc::now();
    let _ = outbound_click::ActiveModel {
        affiliate_offer_id: Set(offer.id),
        product_id: Set(Some(offer.product_id)),
        platform: Set(offer.platform.clone()),
        ip_address: Set(ip),
        user_agent: Set(ua.map(|s| s.chars().take(500).collect())),
        referrer: Set(referer),
        created_at: Set(Some(now)),
        updated_at: Set(Some(now)),
        ..Default::default()
    }
    .insert(&state.db)
    .await;

    let mut resp = redirect_to(&state, &session, StatusCode::FOUND, &offer.affiliate_url);
    resp.headers_mut().insert(
        HeaderName::from_static("x-robots-tag"),
        HeaderValue::from_static("noindex, nofollow"),
    );
    resp.headers_mut().insert(
        header::REFERRER_POLICY,
        HeaderValue::from_static("strict-origin-when-cross-origin"),
    );
    Ok(resp)
}

pub async fn sitemap_xml(State(state): State<AppState>) -> Result<Response, AppError> {
    let store = load_published_products_hydrated(&state.db, None)
        .await
        .map_err(|e| AppError::internal(format!("sitemap store: {e}")))?;
    let mut contents = load_contents_by_type(&state.db, "guide", None, None).await.unwrap_or_default();
    contents.extend(load_contents_by_type(&state.db, "story", None, None).await.unwrap_or_default());
    contents.extend(load_contents_by_type(&state.db, "blog", None, None).await.unwrap_or_default());

    let base = state.config.app_url.trim_end_matches('/').to_string();
    let static_urls = [
        "/",
        "/guides",
        "/stories",
        "/blog",
        "/curation-standards",
        "/faq",
        "/about-us",
        "/editorial-policy",
        "/affiliate-disclosure",
        "/disclaimer",
        "/privacy-policy",
        "/terms",
        "/contact",
    ]
    .into_iter()
    .map(|p| format!("{base}{p}"))
    .collect();

    let cats = store
        .categories
        .into_iter()
        .map(|c: CategoryVm| SitemapCatVm {
            loc: format!("{base}/?q={}", urlencoding::encode(&c.name)),
            updated_at_atom: c.updated_at_atom,
        })
        .collect();

    let xml = SitemapTpl {
        base_url: base,
        static_urls,
        products: store.products,
        contents,
        categories: cats,
    }
    .render()
    .map_err(|e| AppError::internal(format!("sitemap render: {e}")))?;

    Ok(Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, "text/xml; charset=UTF-8")
        .body(axum::body::Body::from(xml))
        .unwrap())
}

async fn static_page(
    state: AppState,
    jar: CookieJar,
    path: &str,
    badge: &'static str,
    title: &'static str,
    subtitle: &'static str,
    body_html: &'static str,
) -> Result<Response, AppError> {
    let (mut session, user, bm_cnt, settings) = load_session_and_user(&state, &jar).await?;
    let full_title = format!("{title} — {}", settings.site_name);
    let nav = make_nav(&settings, &state, &session, user.as_ref(), bm_cnt, &full_title, subtitle, path, "", "");
    render_tpl(&state, &mut session, LegalStaticTpl { nav, badge, title, subtitle, body_html }).await
}

pub async fn about(State(s): State<AppState>, j: CookieJar) -> Result<Response, AppError> {
    static_page(s, j, "/about-us", "Editorial Manifesto", "Read2Buy — Informed Choices for Every Purchase", "Empowering consumers to read carefully and buy with confidence.",
        r#"<section class="bg-white rounded-xl border border-stone-200/80 p-8 sm:p-12 shadow-xs space-y-6"><h2 class="font-serif-editorial text-2xl font-bold text-stone-900 border-b border-stone-100 pb-3">The Read2Buy Philosophy</h2><p class="text-stone-700 leading-relaxed">Modern shopping has become an overwhelming sea of sponsored placements, hype cycles, and superficial unboxings. Read2Buy was created on a straightforward premise: read before you buy. We categorize choices into transparent tiers: <em>Essentials</em>, <em>Select</em>, and <em>Signature</em>.</p></section>"#).await
}
pub async fn philosophy(State(s): State<AppState>, j: CookieJar) -> Result<Response, AppError> {
    static_page(s, j, "/philosophy", "Philosophy & Editorial Integrity", "The Art of Choosing Well", "Explore our 5-dimension curation system and the philosophy of conscious purchasing.",
        r#"<section class="bg-white rounded-xl border border-stone-200/80 p-8 sm:p-12 shadow-xs space-y-6"><h2 class="font-serif-editorial text-2xl font-bold text-stone-900 border-b border-stone-100 pb-3">5 Evaluation Dimensions</h2><ul class="list-disc pl-6 space-y-2 text-stone-700 text-sm"><li><strong>1. Purpose:</strong> Real workflow problem solving.</li><li><strong>2. Craft:</strong> Material tolerances and build quality.</li><li><strong>3. Character:</strong> Intuitive, distraction-free utility.</li><li><strong>4. Longevity:</strong> Multi-year durability.</li><li><strong>5. Value:</strong> Fair utility relative to ownership cost.</li></ul></section>"#).await
}
pub async fn curation_standards(State(s): State<AppState>, j: CookieJar) -> Result<Response, AppError> {
    static_page(s, j, "/curation-standards", "Editorial Methodology", "The Read2Buy Standard", "Independent, verifiable, and transparent product curation backed by zero-paid review policies.",
        r#"<section class="bg-amber-50/70 rounded-xl border border-amber-200/90 p-8 shadow-xs space-y-4"><h2 class="font-serif-editorial text-2xl font-bold text-stone-900">We Are Not a Superficial Rankings Board</h2><p class="text-stone-700 text-sm leading-relaxed">Read2Buy dissects verified strengths, hidden flaws, and purchasing trade-offs across Essentials, Select, and Signature functional tiers with a strict $0 paid review policy.</p></section>"#).await
}
pub async fn faq(State(s): State<AppState>, j: CookieJar) -> Result<Response, AppError> {
    static_page(s, j, "/faq", "Information Center", "Frequently Asked Questions", "Unfiltered, transparent answers for conscious consumers and brand manufacturers.",
        r#"<section class="bg-white rounded-xl border border-stone-200/80 p-8 shadow-xs space-y-6"><h2 class="font-serif-editorial text-xl font-bold text-stone-900">Does Read2Buy sell products directly?</h2><p class="text-sm text-stone-600">No. Read2Buy is an independent research and editorial publication directing readers to authorized retailers at standard retail prices.</p><h2 class="font-serif-editorial text-xl font-bold text-stone-900">Can brands pay for a positive review?</h2><p class="text-sm text-stone-600">Never. We operate with a $0 paid review budget and full editorial independence.</p></section>"#).await
}
pub async fn contact(State(s): State<AppState>, j: CookieJar) -> Result<Response, AppError> {
    static_page(s, j, "/contact", "Communication Desk", "Contact Us", "Open channels for readers sharing real-world feedback and manufacturers providing verified specifications.",
        r#"<div class="grid grid-cols-1 md:grid-cols-2 gap-8"><div class="bg-white rounded-xl border border-stone-200/80 p-8 shadow-xs space-y-4"><span class="text-xs uppercase font-bold tracking-widest text-emerald-800 bg-emerald-50 px-2.5 py-1 rounded border border-emerald-200 inline-block">For Readers &amp; Consumers</span><h2 class="font-serif-editorial text-2xl font-bold text-stone-900">Corrections &amp; Guide Requests</h2><p class="text-sm text-stone-600">Email: <a href="mailto:editorial@read2buy.com" class="font-semibold underline text-stone-900">editorial@read2buy.com</a></p></div><div class="bg-white rounded-xl border border-stone-200/80 p-8 shadow-xs space-y-4"><span class="text-xs uppercase font-bold tracking-widest text-amber-900 bg-amber-50 px-2.5 py-1 rounded border border-amber-200 inline-block">For Manufacturers &amp; Brands</span><h2 class="font-serif-editorial text-2xl font-bold text-stone-900">Technical Specs &amp; Sample Units</h2><p class="text-sm text-stone-600">Email: <a href="mailto:partners@read2buy.com" class="font-semibold underline text-stone-900">partners@read2buy.com</a></p></div></div>"#).await
}
pub async fn editorial_policy(State(s): State<AppState>, j: CookieJar) -> Result<Response, AppError> {
    static_page(s, j, "/editorial-policy", "Editorial Integrity", "Editorial Policy & Integrity Code", "How Read2Buy maintains zero-compromise objectivity across research notes and buying guides.",
        r#"<section class="bg-white rounded-xl border border-stone-200/80 p-8 shadow-xs space-y-4"><p class="text-sm text-stone-700 leading-relaxed">Our curators adhere to primary engineering documentation, real-world ownership defect reports, and clear separation between editorial research and affiliate partner programs.</p></section>"#).await
}
pub async fn affiliate_disclosure(State(s): State<AppState>, j: CookieJar) -> Result<Response, AppError> {
    static_page(s, j, "/affiliate-disclosure", "Compliance", "Affiliate Disclosure & Transparency", "Full disclosure of how referral partnerships fund independent consumer research at zero extra cost to readers.",
        r#"<section class="bg-white rounded-xl border border-stone-200/80 p-8 shadow-xs space-y-4"><p class="text-sm text-stone-700 leading-relaxed">As an associate, Read2Buy may earn a commission from qualifying purchases made through verified merchant links at zero additional cost to buyers. Commission rates never influence scores or verdicts.</p></section>"#).await
}
pub async fn disclaimer(State(s): State<AppState>, j: CookieJar) -> Result<Response, AppError> {
    static_page(s, j, "/disclaimer", "Legal Notice", "Legal Disclaimer", "Scope of technical specifications, pricing estimates, and merchant fulfillment terms.",
        r#"<section class="bg-white rounded-xl border border-stone-200/80 p-8 shadow-xs space-y-4"><p class="text-sm text-stone-700 leading-relaxed">All product specifications, prices, and availability metrics are informational benchmarks subject to retailer updates at purchase time.</p></section>"#).await
}
pub async fn privacy_policy(State(s): State<AppState>, j: CookieJar) -> Result<Response, AppError> {
    static_page(s, j, "/privacy-policy", "Privacy", "Privacy Policy", "How Read2Buy handles account records, bookmarks, and outbound referral logs.",
        r#"<section class="bg-white rounded-xl border border-stone-200/80 p-8 shadow-xs space-y-4"><p class="text-sm text-stone-700 leading-relaxed">We collect only necessary member registration credentials, saved bookmarks, and non-PII click telemetry to verify merchant link reliability.</p></section>"#).await
}
pub async fn terms(State(s): State<AppState>, j: CookieJar) -> Result<Response, AppError> {
    static_page(s, j, "/terms", "Terms", "Terms of Service", "Conditions governing access to Read2Buy publications and member bookmarking tools.",
        r#"<section class="bg-white rounded-xl border border-stone-200/80 p-8 shadow-xs space-y-4"><p class="text-sm text-stone-700 leading-relaxed">By accessing Read2Buy.com, you agree to use published guides and editorial resources for lawful personal or informational reference.</p></section>"#).await
}
