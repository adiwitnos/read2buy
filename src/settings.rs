use crate::entities::site_setting;
use chrono::Utc;
use sea_orm::{ActiveModelTrait, ColumnTrait, DatabaseConnection, EntityTrait, QueryFilter, Set};
use std::collections::HashMap;

#[derive(Clone, Debug)]
pub struct SiteSettings {
    pub site_name: String,
    pub site_slogan: String,
    pub hero_headline: String,
    pub hero_description: String,
    pub contact_email: String,
    pub contact_whatsapp: String,
    pub editorial_statement: String,
    pub ga_id: String,
    pub meta_pixel_id: String,
    pub gtm_id: String,
    pub custom_head: String,
    pub custom_body: String,
}

impl Default for SiteSettings {
    fn default() -> Self {
        Self {
            site_name: "Read2Buy.com".into(),
            site_slogan: "Curated Selections for Conscious Decisions".into(),
            hero_headline: "Read before you buy.".into(),
            hero_description: "Independent research desk evaluating technical merits and long-term durability without paid placements.".into(),
            contact_email: "editorial@read2buy.com".into(),
            contact_whatsapp: "+1-800-READ2BUY".into(),
            editorial_statement: "Independent curation based on rigorous engineering research without paid placements.".into(),
            ga_id: String::new(),
            meta_pixel_id: String::new(),
            gtm_id: String::new(),
            custom_head: String::new(),
            custom_body: String::new(),
        }
    }
}

pub async fn load_site_settings(db: &DatabaseConnection) -> SiteSettings {
    let Ok(rows) = site_setting::Entity::find().all(db).await else {
        return SiteSettings::default();
    };
    let map: HashMap<String, String> = rows
        .into_iter()
        .filter_map(|r| r.value.map(|v| (r.key, v)))
        .collect();
    let d = SiteSettings::default();
    let get = |k: &str, fallback: String| {
        map.get(k)
            .filter(|v| !v.trim().is_empty())
            .cloned()
            .unwrap_or(fallback)
    };
    SiteSettings {
        site_name: get("site_name", d.site_name),
        site_slogan: get("site_slogan", d.site_slogan),
        hero_headline: get("hero_headline", d.hero_headline),
        hero_description: get("hero_description", d.hero_description),
        contact_email: get("contact_email", d.contact_email),
        contact_whatsapp: get("contact_whatsapp", d.contact_whatsapp),
        editorial_statement: get("editorial_statement", d.editorial_statement),
        ga_id: get("tracking_ga_id", String::new()),
        meta_pixel_id: get("tracking_meta_pixel_id", String::new()),
        gtm_id: get("tracking_gtm_id", String::new()),
        custom_head: get("tracking_custom_head", String::new()),
        custom_body: get("tracking_custom_body", String::new()),
    }
}

pub async fn upsert_setting(
    db: &DatabaseConnection,
    key: &str,
    value: &str,
    group: &str,
) -> Result<(), sea_orm::DbErr> {
    let now = Utc::now();
    if let Some(existing) = site_setting::Entity::find()
        .filter(site_setting::Column::Key.eq(key))
        .one(db)
        .await?
    {
        let mut am: site_setting::ActiveModel = existing.into();
        am.value = Set(Some(value.to_string()));
        am.group = Set(group.to_string());
        am.updated_at = Set(Some(now));
        am.update(db).await?;
    } else {
        site_setting::ActiveModel {
            key: Set(key.to_string()),
            group: Set(group.to_string()),
            value: Set(Some(value.to_string())),
            created_at: Set(Some(now)),
            updated_at: Set(Some(now)),
            ..Default::default()
        }
        .insert(db)
        .await?;
    }
    Ok(())
}
