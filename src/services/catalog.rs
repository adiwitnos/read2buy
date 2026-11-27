use crate::entities::{
    affiliate_offer, category, collection, content, content_product, curation_score, product,
    product_bookmark, product_review, research_note,
};
use chrono::{DateTime, NaiveDate, Utc};
use sea_orm::{ColumnTrait, DatabaseConnection, DbErr, EntityTrait, QueryFilter, QueryOrder};
use serde::Deserialize;
use std::collections::{HashMap, HashSet};

#[derive(Clone, Debug, Default)]
pub struct SourceRef {
    pub url: String,
    pub publisher: String,
    pub inspected_at: String,
}

#[derive(Clone, Debug)]
pub struct CategoryVm {
    pub id: u64,
    pub name: String,
    pub slug: String,
    pub description: Option<String>,
    pub products_count: usize,
    pub updated_at_atom: String,
}

#[derive(Clone, Debug)]
pub struct CollectionVm {
    pub id: u64,
    pub name: String,
    pub slug: String,
    pub tagline: Option<String>,
    pub description: Option<String>,
    pub curator_statement: Option<String>,
    pub cover_image: Option<String>,
    pub products_count: usize,
}

#[derive(Clone, Debug)]
pub struct OfferVm {
    pub id: u64,
    pub platform_value: String,
    pub platform_label: String,
    pub seller_name: String,
    pub seller_badge: Option<String>,
    pub affiliate_url: String,
    pub price_num: Option<f64>,
    pub price_formatted: Option<String>,
    pub currency: String,
}

#[derive(Clone, Debug)]
pub struct CurationScoreVm {
    pub score_purpose: String,
    pub score_purpose_pct: i32,
    pub score_craft: String,
    pub score_craft_pct: i32,
    pub score_character: String,
    pub score_character_pct: i32,
    pub score_longevity: String,
    pub score_longevity_pct: i32,
    pub score_value: String,
    pub score_value_pct: i32,
    pub overall_score: String,
    pub verdict: String,
    pub key_strengths: Vec<String>,
    pub trade_offs: Vec<String>,
    pub ideal_for: String,
    pub not_recommended_for: String,
    pub evaluation_method_value: String,
    pub evaluation_method_label: String,
    pub evaluation_method_desc: String,
    pub tested_label: String,
}

#[derive(Clone, Debug)]
pub struct ResearchNoteVm {
    pub method_value: String,
    pub evidence_label: String,
    pub evidence_badge: &'static str,
    pub sources: Vec<SourceRef>,
    pub useful_for: Option<String>,
    pub price_reasonableness: Option<String>,
    pub key_strengths: Vec<String>,
    pub limitations: Vec<String>,
    pub verdict: Option<String>,
}

#[derive(Clone, Debug)]
pub struct ProductReviewVm {
    pub title: String,
    pub headline: Option<String>,
    pub content: String,
    pub verdict_summary: Option<String>,
    pub author_name: String,
    pub reading_time_minutes: u8,
}

#[derive(Clone, Debug)]
pub struct SpecEntry {
    pub key: String,
    pub label: String,
    pub value: String,
}

#[derive(Clone, Debug)]
pub struct ProductVm {
    pub id: u64,
    pub category_id: u64,
    pub category_name: String,
    pub category_slug: String,
    pub collection_id: Option<u64>,
    pub collection_name: Option<String>,
    pub collection_slug: Option<String>,
    pub name: String,
    pub slug: String,
    pub brand: Option<String>,
    pub tagline: Option<String>,
    pub summary: Option<String>,
    pub description: Option<String>,
    pub primary_image: Option<String>,
    pub price_display: String,
    pub has_primary_offer: bool,
    pub primary_offer: Option<OfferVm>,
    pub all_offers: Vec<OfferVm>,
    pub score: Option<CurationScoreVm>,
    pub primary_note: Option<ResearchNoteVm>,
    pub specs_map: HashMap<String, String>,
    pub specs_list: Vec<SpecEntry>,
    pub reviews: Vec<ProductReviewVm>,
    pub pivot_tier: Option<String>,
    pub pivot_curation_reason: Option<String>,
    pub is_bookmarked: bool,
    pub updated_at_atom: String,
}

impl ProductVm {
    pub fn strengths(&self) -> &[String] {
        if let Some(n) = &self.primary_note
            && !n.key_strengths.is_empty()
        {
            return &n.key_strengths;
        }
        if let Some(s) = &self.score {
            return &s.key_strengths;
        }
        &[]
    }

    pub fn limitations(&self) -> &[String] {
        if let Some(n) = &self.primary_note
            && !n.limitations.is_empty()
        {
            return &n.limitations;
        }
        if let Some(s) = &self.score {
            return &s.trade_offs;
        }
        &[]
    }

    pub fn useful_for(&self) -> Option<&str> {
        self.primary_note
            .as_ref()
            .and_then(|n| n.useful_for.as_deref())
            .or_else(|| self.score.as_ref().map(|s| s.ideal_for.as_str()))
    }

    pub fn editorial_verdict(&self) -> Option<&str> {
        self.primary_note
            .as_ref()
            .and_then(|n| n.verdict.as_deref())
            .or_else(|| self.score.as_ref().map(|s| s.verdict.as_str()))
    }

    pub fn spec_val(&self, key: &str) -> Option<&str> {
        self.specs_map.get(key).map(String::as_str)
    }
}

#[derive(Clone, Debug)]
pub struct ContentVm {
    pub id: u64,
    pub content_type: String,
    pub title: String,
    pub slug: String,
    pub headline: Option<String>,
    pub excerpt: Option<String>,
    pub body_html: String,
    pub category_name: Option<String>,
    pub hero_image: Option<String>,
    pub reading_time_minutes: u16,
    pub published_short: String,
    pub published_iso: String,
    pub published_date: String,
    pub updated_iso: String,
    pub updated_at_atom: String,
    pub meta_title: Option<String>,
    pub meta_description: Option<String>,
    pub products: Vec<ProductVm>,
}

#[derive(Clone, Debug)]
pub struct BookmarkItemVm {
    pub id: u64,
    pub notes: Option<String>,
    pub created_short: String,
    pub product: ProductVm,
}

#[derive(Clone, Debug)]
pub struct ComparisonParamRow {
    pub key: String,
    pub label: String,
    pub values: Vec<Option<String>>,
}

#[derive(Clone, Debug)]
pub struct ComparisonTableVm {
    pub products: Vec<ProductVm>,
    pub active_category: Option<CategoryVm>,
    pub categories: Vec<CategoryVm>,
    pub param_rows: Vec<ComparisonParamRow>,
    pub col_width_class: &'static str,
}

pub fn eval_method_label(val: &str) -> (&'static str, &'static str) {
    if val == "direct_tested" {
        (
            "Direct Hands-On Evaluation",
            "Physically evaluated and tested in real-world workflows by the Read2Buy.com editorial desk.",
        )
    } else {
        (
            "Independent Specification Audit",
            "Evaluated through an independent audit of technical specifications, material tolerances, price-to-value benchmarks, and verified long-term feedback.",
        )
    }
}

pub fn evidence_badge(val: &str) -> (&'static str, &'static str) {
    match val {
        "limited" => ("Moderate", "bg-amber-50 text-amber-800 border-amber-200"),
        "insufficient" => ("Limited", "bg-rose-50 text-rose-800 border-rose-200"),
        _ => ("Robust", "bg-emerald-50 text-emerald-800 border-emerald-200"),
    }
}

pub fn platform_label(val: &str) -> &'static str {
    match val {
        "amazon" => "Amazon",
        "shopee" => "Shopee",
        "tiktok_shop" => "TikTok Shop",
        "tokopedia" => "Tokopedia",
        "direct" => "Official Brand Store",
        _ => "Official Partner",
    }
}

pub fn tier_info(val: &str) -> (&'static str, &'static str, &'static str, &'static str) {
    match val {
        "select" => (
            "Select",
            "Optimal balance of performance, durability, and daily ownership value.",
            "bg-amber-50 text-amber-900 border-amber-200",
            "bg-amber-600",
        ),
        "signature" => (
            "Signature",
            "Uncompromising build, refined ergonomics, or specialized capability for intensive use.",
            "bg-stone-900 text-stone-100 border-stone-800",
            "bg-amber-400",
        ),
        _ => (
            "Essentials",
            "Reliably meets core functional requirements with controlled cost.",
            "bg-emerald-50 text-emerald-800 border-emerald-200",
            "bg-emerald-600",
        ),
    }
}

pub fn format_usd(amount: f64) -> String {
    let whole = amount.trunc() as i64;
    let frac = ((amount - (whole as f64)).abs() * 100.0).round() as i64;
    let s = whole.abs().to_string();
    let mut out = String::new();
    for (idx, ch) in s.chars().rev().enumerate() {
        if idx > 0 && idx % 3 == 0 {
            out.push(',');
        }
        out.push(ch);
    }
    let grouped: String = out.chars().rev().collect();
    if amount < 0.0 {
        format!("-${grouped}.{frac:02}")
    } else {
        format!("${grouped}.{frac:02}")
    }
}

pub fn html_escape(raw: &str) -> String {
    raw.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

pub fn nl2br_escaped(raw: &str) -> String {
    html_escape(raw).replace("\r\n", "\n").replace('\n', "<br>\n")
}

pub fn format_spec_label(key: &str) -> String {
    match key {
        "material" => "Material & Build".into(),
        "color_temperature" => "Color Temperature".into(),
        "illuminance" => "Illuminance (Lux)".into(),
        "power_input" => "Power Consumption".into(),
        "dimensions" | "dimensi" => "Dimensions".into(),
        "weight" => "Weight".into(),
        "thickness" => "Thickness".into(),
        "adjustment" => "Angle / Height Adjustment".into(),
        "compatibility" => "Device Compatibility".into(),
        "tipe" => "Type & Primary Function".into(),
        "kecepatan" => "Operational Speed".into(),
        "kapasitas_tinta" => "Ink Volume / Capacity".into(),
        "kapasitas_adf" => "ADF Document Capacity".into(),
        "konektivitas" => "Connectivity & Ports".into(),
        "resolusi_cetak" => "Print Resolution".into(),
        "kapasitas" => "Storage Capacity".into(),
        "bandwidth" => "Bandwidth & Data".into(),
        "domain" => "Domain Policy".into(),
        "email" => "Email Hosting".into(),
        "color" => "Color Variants".into(),
        other => other
            .split('_')
            .filter(|w| !w.is_empty())
            .map(|w| {
                let mut chs = w.chars();
                match chs.next() {
                    Some(c) => format!("{}{}", c.to_uppercase(), chs.as_str()),
                    None => String::new(),
                }
            })
            .collect::<Vec<_>>()
            .join(" "),
    }
}

fn parse_str_array(raw: Option<&str>) -> Vec<String> {
    let Some(s) = raw else { return vec![] };
    serde_json::from_str::<Vec<String>>(s).unwrap_or_default()
}

#[derive(Deserialize)]
struct RawSource {
    url: Option<String>,
    publisher: Option<String>,
    inspected_at: Option<String>,
}

fn parse_sources(raw: Option<&str>) -> Vec<SourceRef> {
    let Some(s) = raw else { return vec![] };
    let Ok(items) = serde_json::from_str::<Vec<RawSource>>(s) else {
        return vec![];
    };
    items
        .into_iter()
        .map(|i| {
            let url = i.url.unwrap_or_else(|| "#".into());
            let host = url
                .split("://")
                .nth(1)
                .and_then(|rest| rest.split('/').next())
                .unwrap_or("Source")
                .to_string();
            SourceRef {
                publisher: i.publisher.filter(|p| !p.is_empty()).unwrap_or(host),
                url,
                inspected_at: i.inspected_at.unwrap_or_else(|| "2026".into()),
            }
        })
        .collect()
}

fn parse_specs(raw: Option<&str>) -> (HashMap<String, String>, Vec<SpecEntry>) {
    let Some(s) = raw else {
        return (HashMap::new(), vec![]);
    };
    let Ok(serde_json::Value::Object(map)) = serde_json::from_str::<serde_json::Value>(s) else {
        return (HashMap::new(), vec![]);
    };
    let mut hm = HashMap::new();
    let mut vec = Vec::new();
    for (k, v) in map {
        let val_str = match v {
            serde_json::Value::String(st) => st,
            serde_json::Value::Array(arr) => arr
                .into_iter()
                .filter_map(|x| x.as_str().map(str::to_string))
                .collect::<Vec<_>>()
                .join(", "),
            other => other.to_string(),
        };
        let label = format_spec_label(&k);
        hm.insert(k.clone(), val_str.clone());
        vec.push(SpecEntry {
            key: k,
            label,
            value: val_str,
        });
    }
    (hm, vec)
}

fn to_f64_str(d: sea_orm::prelude::Decimal) -> f64 {
    d.to_string().parse::<f64>().unwrap_or(0.0)
}

fn format_date_short(dt: Option<DateTime<Utc>>, fallback: &str) -> String {
    dt.map(|d| d.format("%b %d, %Y").to_string())
        .unwrap_or_else(|| fallback.to_string())
}

pub fn format_naive_month(d: Option<NaiveDate>) -> String {
    d.map(|x| format!("Tested: {}", x.format("%b %Y")))
        .unwrap_or_else(|| "Verified".into())
}

fn offer_to_vm(o: &affiliate_offer::Model) -> OfferVm {
    let price_num = o.price.map(to_f64_str);
    OfferVm {
        id: o.id,
        platform_value: o.platform.clone(),
        platform_label: platform_label(&o.platform).to_string(),
        seller_name: o.seller_name.clone().unwrap_or_else(|| "Authorized Partner".into()),
        seller_badge: o.seller_badge.clone(),
        affiliate_url: o.affiliate_url.clone(),
        price_num,
        price_formatted: price_num.map(format_usd),
        currency: o.currency.clone(),
    }
}

fn score_to_vm(s: &curation_score::Model) -> CurationScoreVm {
    let sp = to_f64_str(s.score_purpose);
    let sc = to_f64_str(s.score_craft);
    let sch = to_f64_str(s.score_character);
    let sl = to_f64_str(s.score_longevity);
    let sv = to_f64_str(s.score_value);
    let ov = to_f64_str(s.overall_score);
    let (label, desc) = eval_method_label(&s.evaluation_method);
    CurationScoreVm {
        score_purpose: format!("{sp:.1}"),
        score_purpose_pct: ((sp / 10.0) * 100.0).round() as i32,
        score_craft: format!("{sc:.1}"),
        score_craft_pct: ((sc / 10.0) * 100.0).round() as i32,
        score_character: format!("{sch:.1}"),
        score_character_pct: ((sch / 10.0) * 100.0).round() as i32,
        score_longevity: format!("{sl:.1}"),
        score_longevity_pct: ((sl / 10.0) * 100.0).round() as i32,
        score_value: format!("{sv:.1}"),
        score_value_pct: ((sv / 10.0) * 100.0).round() as i32,
        overall_score: format!("{ov:.1}"),
        verdict: s.verdict.clone(),
        key_strengths: parse_str_array(s.key_strengths.as_deref()),
        trade_offs: parse_str_array(s.trade_offs.as_deref()),
        ideal_for: s.ideal_for.clone(),
        not_recommended_for: s.not_recommended_for.clone(),
        evaluation_method_value: s.evaluation_method.clone(),
        evaluation_method_label: label.into(),
        evaluation_method_desc: desc.into(),
        tested_label: format_naive_month(s.tested_at),
    }
}

fn note_to_vm(n: &research_note::Model) -> ResearchNoteVm {
    let (ev_lbl, ev_cls) = evidence_badge(&n.evidence_strength);
    ResearchNoteVm {
        method_value: n.method.clone(),
        evidence_label: ev_lbl.into(),
        evidence_badge: ev_cls,
        sources: parse_sources(n.sources.as_deref()),
        useful_for: n.useful_for.clone(),
        price_reasonableness: n.price_reasonableness.clone(),
        key_strengths: parse_str_array(n.key_strengths.as_deref()),
        limitations: parse_str_array(n.limitations.as_deref()),
        verdict: n.verdict.clone(),
    }
}

pub struct HydratedStore {
    pub categories: Vec<CategoryVm>,
    pub collections: Vec<CollectionVm>,
    pub products: Vec<ProductVm>,
}

pub async fn load_published_products_hydrated(
    db: &DatabaseConnection,
    viewer_id: Option<u64>,
) -> Result<HydratedStore, DbErr> {
    let now = Utc::now();
    let cats = category::Entity::find()
        .filter(category::Column::IsActive.eq(true))
        .order_by_asc(category::Column::SortOrder)
        .all(db)
        .await?;
    let cols = collection::Entity::find()
        .filter(collection::Column::IsActive.eq(true))
        .order_by_asc(collection::Column::SortOrder)
        .all(db)
        .await?;
    let prods = product::Entity::find()
        .filter(product::Column::IsActive.eq(true))
        .filter(product::Column::PublishedAt.is_not_null())
        .filter(product::Column::PublishedAt.lte(now))
        .order_by_desc(product::Column::PublishedAt)
        .all(db)
        .await?;

    let scores = curation_score::Entity::find().all(db).await?;
    let notes = research_note::Entity::find()
        .order_by_desc(research_note::Column::ReviewedAt)
        .all(db)
        .await?;
    let offers = affiliate_offer::Entity::find()
        .filter(affiliate_offer::Column::IsActive.eq(true))
        .order_by_desc(affiliate_offer::Column::IsPrimary)
        .order_by_asc(affiliate_offer::Column::Price)
        .all(db)
        .await?;
    let reviews = product_review::Entity::find()
        .filter(product_review::Column::PublishedAt.is_not_null())
        .filter(product_review::Column::PublishedAt.lte(now))
        .all(db)
        .await?;

    let bookmarked_ids: HashSet<u64> = if let Some(uid) = viewer_id {
        product_bookmark::Entity::find()
            .filter(product_bookmark::Column::UserId.eq(uid))
            .all(db)
            .await?
            .into_iter()
            .map(|b| b.product_id)
            .collect()
    } else {
        HashSet::new()
    };

    let cat_map: HashMap<u64, &category::Model> = cats.iter().map(|c| (c.id, c)).collect();
    let col_map: HashMap<u64, &collection::Model> = cols.iter().map(|c| (c.id, c)).collect();
    let score_map: HashMap<u64, &curation_score::Model> = scores.iter().map(|s| (s.product_id, s)).collect();

    let mut note_map: HashMap<u64, &research_note::Model> = HashMap::new();
    for n in &notes {
        note_map.entry(n.product_id).or_insert(n);
    }

    let mut offer_map: HashMap<u64, Vec<OfferVm>> = HashMap::new();
    for o in &offers {
        offer_map.entry(o.product_id).or_default().push(offer_to_vm(o));
    }

    let mut review_map: HashMap<u64, Vec<ProductReviewVm>> = HashMap::new();
    for r in &reviews {
        review_map.entry(r.product_id).or_default().push(ProductReviewVm {
            title: r.title.clone(),
            headline: r.headline.clone(),
            content: r.content.clone(),
            verdict_summary: r.verdict_summary.clone(),
            author_name: r.author_name.clone(),
            reading_time_minutes: r.reading_time_minutes,
        });
    }

    let mut cat_counts: HashMap<u64, usize> = HashMap::new();
    let mut col_counts: HashMap<u64, usize> = HashMap::new();
    let mut prod_vms = Vec::new();

    for p in &prods {
        *cat_counts.entry(p.category_id).or_default() += 1;
        if let Some(cid) = p.collection_id {
            *col_counts.entry(cid).or_default() += 1;
        }
        let cat_opt = cat_map.get(&p.category_id).copied();
        let col_opt = p.collection_id.and_then(|cid| col_map.get(&cid).copied());
        let p_offers = offer_map.remove(&p.id).unwrap_or_default();
        let primary_offer = p_offers.first().cloned();
        let price_display = primary_offer
            .as_ref()
            .and_then(|o| o.price_formatted.clone())
            .or_else(|| p.estimated_price_min.map(|m| format_usd(m as f64)))
            .unwrap_or_else(|| "Check Retailer".into());
        let (specs_map, specs_list) = parse_specs(p.specifications.as_deref());

        prod_vms.push(ProductVm {
            id: p.id,
            category_id: p.category_id,
            category_name: cat_opt.map(|c| c.name.clone()).unwrap_or_else(|| "General".into()),
            category_slug: cat_opt.map(|c| c.slug.clone()).unwrap_or_default(),
            collection_id: p.collection_id,
            collection_name: col_opt.map(|c| c.name.clone()),
            collection_slug: col_opt.map(|c| c.slug.clone()),
            name: p.name.clone(),
            slug: p.slug.clone(),
            brand: p.brand.clone(),
            tagline: p.tagline.clone(),
            summary: p.summary.clone(),
            description: p.description.clone(),
            primary_image: p.primary_image.clone(),
            price_display,
            has_primary_offer: primary_offer.is_some(),
            primary_offer,
            all_offers: p_offers,
            score: score_map.get(&p.id).map(|s| score_to_vm(s)),
            primary_note: note_map.get(&p.id).map(|n| note_to_vm(n)),
            specs_map,
            specs_list,
            reviews: review_map.remove(&p.id).unwrap_or_default(),
            pivot_tier: None,
            pivot_curation_reason: None,
            is_bookmarked: bookmarked_ids.contains(&p.id),
            updated_at_atom: p.updated_at.unwrap_or(now).to_rfc3339(),
        });
    }

    let categories = cats
        .iter()
        .map(|c| CategoryVm {
            id: c.id,
            name: c.name.clone(),
            slug: c.slug.clone(),
            description: c.description.clone(),
            products_count: *cat_counts.get(&c.id).unwrap_or(&0),
            updated_at_atom: c.updated_at.unwrap_or(now).to_rfc3339(),
        })
        .collect();

    let collections = cols
        .iter()
        .filter(|c| c.is_featured || *col_counts.get(&c.id).unwrap_or(&0) > 0)
        .map(|c| CollectionVm {
            id: c.id,
            name: c.name.clone(),
            slug: c.slug.clone(),
            tagline: c.tagline.clone(),
            description: c.description.clone(),
            curator_statement: c.curator_statement.clone(),
            cover_image: c.cover_image.clone(),
            products_count: *col_counts.get(&c.id).unwrap_or(&0),
        })
        .collect();

    Ok(HydratedStore {
        categories,
        collections,
        products: prod_vms,
    })
}

pub fn build_comparison_table(
    store: &HydratedStore,
    selected_category_slug: &str,
) -> Option<ComparisonTableVm> {
    let comp_cats: Vec<CategoryVm> = store
        .categories
        .iter()
        .filter(|c| c.products_count > 0)
        .cloned()
        .collect();

    let active_cat = if !selected_category_slug.is_empty() {
        comp_cats.iter().find(|c| c.slug == selected_category_slug).cloned()
    } else {
        None
    }
    .or_else(|| {
        comp_cats
            .iter()
            .find(|c| c.products_count >= 2)
            .cloned()
            .or_else(|| comp_cats.first().cloned())
    });

    let active = active_cat?;
    let comp_products: Vec<ProductVm> = store
        .products
        .iter()
        .filter(|p| p.category_id == active.id)
        .take(4)
        .cloned()
        .collect();

    if comp_products.is_empty() {
        return None;
    }

    // Collect unique specification keys preserving appearance order
    let mut keys = Vec::new();
    for p in &comp_products {
        for entry in &p.specs_list {
            if !keys.contains(&entry.key) {
                keys.push(entry.key.clone());
            }
        }
    }

    let param_rows = keys
        .into_iter()
        .map(|k| ComparisonParamRow {
            label: format_spec_label(&k),
            values: comp_products
                .iter()
                .map(|p| p.specs_map.get(&k).cloned())
                .collect(),
            key: k,
        })
        .collect();

    let col_width_class = match comp_products.len() {
        2 => "w-1/2 min-w-[280px]",
        3 => "w-1/3 min-w-[270px]",
        _ => "w-1/4 min-w-[260px]",
    };

    Some(ComparisonTableVm {
        products: comp_products,
        active_category: Some(active),
        categories: comp_cats,
        param_rows,
        col_width_class,
    })
}

pub async fn load_contents_by_type(
    db: &DatabaseConnection,
    content_type: &str,
    limit: Option<usize>,
    hydrate_products: Option<&HydratedStore>,
) -> Result<Vec<ContentVm>, DbErr> {
    let now = Utc::now();
    let rows = content::Entity::find()
        .filter(content::Column::ContentType.eq(content_type))
        .filter(content::Column::Status.eq("published"))
        .filter(content::Column::PublishedAt.is_not_null())
        .filter(content::Column::PublishedAt.lte(now))
        .order_by_desc(content::Column::PublishedAt)
        .all(db)
        .await?;

    let cats = category::Entity::find().all(db).await?;
    let cat_map: HashMap<u64, String> = cats.into_iter().map(|c| (c.id, c.name)).collect();

    let mut cp_map: HashMap<u64, Vec<content_product::Model>> = HashMap::new();
    if hydrate_products.is_some() {
        let cps = content_product::Entity::find()
            .order_by_asc(content_product::Column::SortOrder)
            .all(db)
            .await?;
        for cp in cps {
            cp_map.entry(cp.content_id).or_default().push(cp);
        }
    }

    let mut out = Vec::new();
    for c in rows {
        if let Some(max) = limit
            && out.len() >= max
        {
            break;
        }
        let mut linked_prods = Vec::new();
        if let Some(store) = hydrate_products
            && let Some(cps) = cp_map.get(&c.id)
        {
            for cp in cps {
                if let Some(mut p) = store.products.iter().find(|x| x.id == cp.product_id).cloned() {
                    p.pivot_tier = Some(cp.tier.clone());
                    p.pivot_curation_reason = cp.curation_reason.clone();
                    linked_prods.push(p);
                }
            }
        }
        out.push(ContentVm {
            id: c.id,
            content_type: c.content_type,
            title: c.title,
            slug: c.slug,
            headline: c.headline,
            excerpt: c.excerpt,
            body_html: nl2br_escaped(&c.body),
            category_name: c.category_id.and_then(|cid| cat_map.get(&cid).cloned()),
            hero_image: c.hero_image,
            reading_time_minutes: c.reading_time_minutes,
            published_short: format_date_short(c.published_at, "Published"),
            published_iso: c.published_at.unwrap_or(now).to_rfc3339(),
            published_date: c
                .published_at
                .unwrap_or(now)
                .format("%Y-%m-%d")
                .to_string(),
            updated_iso: c.updated_at.unwrap_or(now).to_rfc3339(),
            updated_at_atom: c.updated_at.unwrap_or(now).to_rfc3339(),
            meta_title: c.meta_title,
            meta_description: c.meta_description,
            products: linked_prods,
        });
    }
    Ok(out)
}
