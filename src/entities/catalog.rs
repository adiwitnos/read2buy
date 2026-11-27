pub mod category {
    use chrono::{DateTime, Utc};
    use sea_orm::entity::prelude::*;

    #[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel)]
    #[sea_orm(table_name = "categories")]
    pub struct Model {
        #[sea_orm(primary_key)]
        pub id: u64,
        pub name: String,
        pub slug: String,
        pub description: Option<String>,
        pub icon: Option<String>,
        pub sort_order: u32,
        pub is_active: bool,
        pub created_at: Option<DateTime<Utc>>,
        pub updated_at: Option<DateTime<Utc>>,
    }

    #[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
    pub enum Relation {}

    impl ActiveModelBehavior for ActiveModel {}
}

pub mod collection {
    use chrono::{DateTime, Utc};
    use sea_orm::entity::prelude::*;

    #[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel)]
    #[sea_orm(table_name = "collections")]
    pub struct Model {
        #[sea_orm(primary_key)]
        pub id: u64,
        pub name: String,
        pub slug: String,
        pub tagline: Option<String>,
        pub description: Option<String>,
        pub curator_statement: Option<String>,
        pub cover_image: Option<String>,
        pub sort_order: u32,
        pub is_featured: bool,
        pub is_active: bool,
        pub created_at: Option<DateTime<Utc>>,
        pub updated_at: Option<DateTime<Utc>>,
    }

    #[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
    pub enum Relation {}

    impl ActiveModelBehavior for ActiveModel {}
}

pub mod product {
    use chrono::{DateTime, Utc};
    use sea_orm::entity::prelude::*;

    #[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel)]
    #[sea_orm(table_name = "products")]
    pub struct Model {
        #[sea_orm(primary_key)]
        pub id: u64,
        pub category_id: u64,
        pub collection_id: Option<u64>,
        pub name: String,
        pub slug: String,
        pub brand: Option<String>,
        pub tagline: Option<String>,
        pub summary: Option<String>,
        pub description: Option<String>,
        pub specifications: Option<String>,
        pub primary_image: Option<String>,
        pub gallery_images: Option<String>,
        pub estimated_price_min: Option<u64>,
        pub estimated_price_max: Option<u64>,
        pub is_featured: bool,
        pub is_active: bool,
        pub published_at: Option<DateTime<Utc>>,
        pub created_at: Option<DateTime<Utc>>,
        pub updated_at: Option<DateTime<Utc>>,
    }

    #[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
    pub enum Relation {}

    impl ActiveModelBehavior for ActiveModel {}
}

pub mod curation_score {
    use chrono::{DateTime, NaiveDate, Utc};
    use sea_orm::entity::prelude::*;

    #[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel)]
    #[sea_orm(table_name = "curation_scores")]
    pub struct Model {
        #[sea_orm(primary_key)]
        pub id: u64,
        pub product_id: u64,
        pub score_purpose: Decimal,
        pub score_craft: Decimal,
        pub score_character: Decimal,
        pub score_longevity: Decimal,
        pub score_value: Decimal,
        pub overall_score: Decimal,
        pub verdict: String,
        pub key_strengths: Option<String>,
        pub trade_offs: Option<String>,
        pub ideal_for: String,
        pub not_recommended_for: String,
        pub evaluation_method: String,
        pub tested_at: Option<NaiveDate>,
        pub tested_by: Option<String>,
        pub testing_notes: Option<String>,
        pub created_at: Option<DateTime<Utc>>,
        pub updated_at: Option<DateTime<Utc>>,
    }

    #[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
    pub enum Relation {}

    impl ActiveModelBehavior for ActiveModel {}
}

pub mod affiliate_program {
    use chrono::{DateTime, Utc};
    use sea_orm::entity::prelude::*;

    #[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel)]
    #[sea_orm(table_name = "affiliate_programs")]
    pub struct Model {
        #[sea_orm(primary_key)]
        pub id: u64,
        pub name: String,
        pub slug: String,
        pub network: Option<String>,
        pub status: String,
        pub approved_channels: Option<String>,
        pub terms_url: Option<String>,
        pub commission_rate_notes: Option<String>,
        pub compliance_notes: Option<String>,
        pub last_checked_at: Option<DateTime<Utc>>,
        pub created_at: Option<DateTime<Utc>>,
        pub updated_at: Option<DateTime<Utc>>,
    }

    #[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
    pub enum Relation {}

    impl ActiveModelBehavior for ActiveModel {}
}

pub mod affiliate_offer {
    use chrono::{DateTime, Utc};
    use sea_orm::entity::prelude::*;

    #[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel)]
    #[sea_orm(table_name = "affiliate_offers")]
    pub struct Model {
        #[sea_orm(primary_key)]
        pub id: u64,
        pub product_id: u64,
        pub affiliate_program_id: Option<u64>,
        pub platform: String,
        pub seller_name: Option<String>,
        pub seller_badge: Option<String>,
        pub affiliate_url: String,
        pub disclosure_label: Option<String>,
        pub price: Option<Decimal>,
        pub currency: String,
        pub is_active: bool,
        pub is_eligible: bool,
        pub is_primary: bool,
        pub last_verified_at: Option<DateTime<Utc>>,
        pub compliance_notes: Option<String>,
        pub created_at: Option<DateTime<Utc>>,
        pub updated_at: Option<DateTime<Utc>>,
    }

    #[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
    pub enum Relation {}

    impl ActiveModelBehavior for ActiveModel {}
}

pub mod product_review {
    use chrono::{DateTime, Utc};
    use sea_orm::entity::prelude::*;

    #[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel)]
    #[sea_orm(table_name = "product_reviews")]
    pub struct Model {
        #[sea_orm(primary_key)]
        pub id: u64,
        pub product_id: u64,
        pub title: String,
        pub slug: String,
        pub headline: Option<String>,
        pub excerpt: Option<String>,
        pub content: String,
        pub verdict_summary: Option<String>,
        pub author_name: String,
        pub reading_time_minutes: u8,
        pub published_at: Option<DateTime<Utc>>,
        pub created_at: Option<DateTime<Utc>>,
        pub updated_at: Option<DateTime<Utc>>,
    }

    #[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
    pub enum Relation {}

    impl ActiveModelBehavior for ActiveModel {}
}

pub mod outbound_click {
    use chrono::{DateTime, Utc};
    use sea_orm::entity::prelude::*;

    #[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel)]
    #[sea_orm(table_name = "outbound_clicks")]
    pub struct Model {
        #[sea_orm(primary_key)]
        pub id: u64,
        pub affiliate_offer_id: u64,
        pub product_id: Option<u64>,
        pub platform: String,
        pub ip_address: Option<String>,
        pub user_agent: Option<String>,
        pub referrer: Option<String>,
        pub created_at: Option<DateTime<Utc>>,
        pub updated_at: Option<DateTime<Utc>>,
    }

    #[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
    pub enum Relation {}

    impl ActiveModelBehavior for ActiveModel {}
}

pub mod content {
    use chrono::{DateTime, Utc};
    use sea_orm::entity::prelude::*;

    #[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel)]
    #[sea_orm(table_name = "contents")]
    pub struct Model {
        #[sea_orm(primary_key)]
        pub id: u64,
        pub category_id: Option<u64>,
        #[sea_orm(column_name = "type")]
        pub content_type: String,
        pub title: String,
        pub slug: String,
        pub headline: Option<String>,
        pub excerpt: Option<String>,
        pub body: String,
        pub status: String,
        pub hero_image: Option<String>,
        pub reading_time_minutes: u16,
        pub published_at: Option<DateTime<Utc>>,
        pub meta_title: Option<String>,
        pub meta_description: Option<String>,
        pub created_at: Option<DateTime<Utc>>,
        pub updated_at: Option<DateTime<Utc>>,
    }

    #[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
    pub enum Relation {}

    impl ActiveModelBehavior for ActiveModel {}
}

pub mod content_product {
    use chrono::{DateTime, Utc};
    use sea_orm::entity::prelude::*;

    #[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel)]
    #[sea_orm(table_name = "content_products")]
    pub struct Model {
        #[sea_orm(primary_key)]
        pub id: u64,
        pub content_id: u64,
        pub product_id: u64,
        pub tier: String,
        pub curation_reason: Option<String>,
        pub context_headline: Option<String>,
        pub sort_order: u16,
        pub created_at: Option<DateTime<Utc>>,
        pub updated_at: Option<DateTime<Utc>>,
    }

    #[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
    pub enum Relation {}

    impl ActiveModelBehavior for ActiveModel {}
}

pub mod research_note {
    use chrono::{DateTime, NaiveDate, Utc};
    use sea_orm::entity::prelude::*;

    #[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel)]
    #[sea_orm(table_name = "research_notes")]
    pub struct Model {
        #[sea_orm(primary_key)]
        pub id: u64,
        pub product_id: u64,
        pub method: String,
        pub evidence_strength: String,
        pub sources: Option<String>,
        pub useful_for: Option<String>,
        pub price_reasonableness: Option<String>,
        pub key_strengths: Option<String>,
        pub limitations: Option<String>,
        pub verdict: Option<String>,
        pub manufacturer_sample_brand: Option<String>,
        pub reviewed_by: Option<String>,
        pub reviewed_at: Option<NaiveDate>,
        pub created_at: Option<DateTime<Utc>>,
        pub updated_at: Option<DateTime<Utc>>,
    }

    #[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
    pub enum Relation {}

    impl ActiveModelBehavior for ActiveModel {}
}

pub mod commission_entry {
    use chrono::{DateTime, Utc};
    use sea_orm::entity::prelude::*;

    #[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel)]
    #[sea_orm(table_name = "commission_entries")]
    pub struct Model {
        #[sea_orm(primary_key)]
        pub id: u64,
        pub affiliate_program_id: u64,
        pub provider_ref: Option<String>,
        pub period: String,
        pub status: String,
        pub amount: u64,
        pub currency: String,
        pub paid_at: Option<DateTime<Utc>>,
        pub notes: Option<String>,
        pub created_at: Option<DateTime<Utc>>,
        pub updated_at: Option<DateTime<Utc>>,
    }

    #[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
    pub enum Relation {}

    impl ActiveModelBehavior for ActiveModel {}
}
