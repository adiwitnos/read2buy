use axum::{
    body::Body,
    http::{header, Request, StatusCode},
};
use chrono::Utc;
use core_config::SiteConfig;
use core_mail::MemoryMailer;
use http_body_util::BodyExt;
use read2buy::{
    build_router,
    entities::{
        affiliate_offer, affiliate_program, category, collection, content, content_product,
        curation_score, outbound_click, password_reset_token, product, product_bookmark,
        research_note, site_setting, user,
    },
    state::AppState,
};
use sea_orm::{
    prelude::Decimal, ActiveModelTrait, ColumnTrait, ConnectionTrait, Database, DatabaseConnection,
    EntityTrait, PaginatorTrait, QueryFilter, Set,
};
use std::{str::FromStr, sync::Arc};
use tower::ServiceExt;

static DB_LOCK: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

async fn setup_mysql_test_db() -> (DatabaseConnection, tokio::sync::MutexGuard<'static, ()>) {
    let guard = DB_LOCK.lock().await;
    let url = std::env::var("TEST_DATABASE_URL").unwrap_or_else(|_| "mysql://rust_dev:rust_dev_local_2026@127.0.0.1:3306/read2buy_test".to_string());

    let db = Database::connect(&url)
        .await
        .expect("connect read2buy_test mysql");

    db.execute_unprepared("SET FOREIGN_KEY_CHECKS = 0")
        .await
        .unwrap();
    for tbl in [
        "commission_entries",
        "outbound_clicks",
        "affiliate_offers",
        "affiliate_programs",
        "research_notes",
        "content_products",
        "contents",
        "product_reviews",
        "curation_scores",
        "product_bookmarks",
        "products",
        "collections",
        "categories",
        "site_settings",
        "password_reset_tokens",
        "sessions",
        "users",
    ] {
        db.execute_unprepared(&format!("DROP TABLE IF EXISTS `{tbl}`"))
            .await
            .unwrap();
    }

    let ddls = [
        "CREATE TABLE `users` (
            `id` bigint(20) NOT NULL AUTO_INCREMENT,
            `name` varchar(255) NOT NULL,
            `email` varchar(255) NOT NULL,
            `role` varchar(255) NOT NULL DEFAULT 'member',
            `email_verified_at` timestamp NULL DEFAULT NULL,
            `password` varchar(255) NOT NULL,
            `remember_token` varchar(100) DEFAULT NULL,
            `totp_secret` text DEFAULT NULL,
            `totp_enabled` tinyint(1) NOT NULL DEFAULT 0,
            `totp_recovery_codes` text DEFAULT NULL,
            `totp_last_step` bigint DEFAULT NULL,
            `created_at` timestamp NULL DEFAULT NULL,
            `updated_at` timestamp NULL DEFAULT NULL,
            PRIMARY KEY (`id`),
            UNIQUE KEY `users_email_unique` (`email`)
        ) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci",
        "CREATE TABLE `password_reset_tokens` (
            `email` varchar(255) NOT NULL,
            `token` varchar(255) NOT NULL,
            `created_at` timestamp NULL DEFAULT NULL,
            PRIMARY KEY (`email`)
        ) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci",
        "CREATE TABLE `sessions` (
            `id` varchar(255) NOT NULL,
            `user_id` bigint(20) unsigned DEFAULT NULL,
            `ip_address` varchar(45) DEFAULT NULL,
            `user_agent` text DEFAULT NULL,
            `payload` longtext NOT NULL,
            `last_activity` int(11) NOT NULL,
            PRIMARY KEY (`id`),
            KEY `sessions_user_id_index` (`user_id`),
            KEY `sessions_last_activity_index` (`last_activity`)
        ) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci",
        "CREATE TABLE `site_settings` (
            `id` bigint(20) NOT NULL AUTO_INCREMENT,
            `key` varchar(255) NOT NULL,
            `group` varchar(255) NOT NULL DEFAULT 'general',
            `value` text DEFAULT NULL,
            `created_at` timestamp NULL DEFAULT NULL,
            `updated_at` timestamp NULL DEFAULT NULL,
            PRIMARY KEY (`id`),
            UNIQUE KEY `site_settings_key_unique` (`key`)
        ) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci",
        "CREATE TABLE `categories` (
            `id` bigint(20) NOT NULL AUTO_INCREMENT,
            `name` varchar(255) NOT NULL,
            `slug` varchar(255) NOT NULL,
            `description` text DEFAULT NULL,
            `icon` varchar(255) DEFAULT NULL,
            `sort_order` int(10) NOT NULL DEFAULT 0,
            `is_active` tinyint(1) NOT NULL DEFAULT 1,
            `created_at` timestamp NULL DEFAULT NULL,
            `updated_at` timestamp NULL DEFAULT NULL,
            PRIMARY KEY (`id`),
            UNIQUE KEY `categories_slug_unique` (`slug`)
        ) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci",
        "CREATE TABLE `collections` (
            `id` bigint(20) NOT NULL AUTO_INCREMENT,
            `name` varchar(255) NOT NULL,
            `slug` varchar(255) NOT NULL,
            `tagline` varchar(255) DEFAULT NULL,
            `description` text DEFAULT NULL,
            `curator_statement` text DEFAULT NULL,
            `cover_image` varchar(255) DEFAULT NULL,
            `sort_order` int(10) NOT NULL DEFAULT 0,
            `is_featured` tinyint(1) NOT NULL DEFAULT 0,
            `is_active` tinyint(1) NOT NULL DEFAULT 1,
            `created_at` timestamp NULL DEFAULT NULL,
            `updated_at` timestamp NULL DEFAULT NULL,
            PRIMARY KEY (`id`),
            UNIQUE KEY `collections_slug_unique` (`slug`)
        ) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci",
        "CREATE TABLE `products` (
            `id` bigint(20) NOT NULL AUTO_INCREMENT,
            `category_id` bigint(20) NOT NULL,
            `collection_id` bigint(20) DEFAULT NULL,
            `name` varchar(255) NOT NULL,
            `slug` varchar(255) NOT NULL,
            `brand` varchar(255) DEFAULT NULL,
            `tagline` varchar(255) DEFAULT NULL,
            `summary` text DEFAULT NULL,
            `description` text DEFAULT NULL,
            `specifications` longtext DEFAULT NULL,
            `primary_image` varchar(255) DEFAULT NULL,
            `gallery_images` longtext DEFAULT NULL,
            `estimated_price_min` bigint(20) DEFAULT NULL,
            `estimated_price_max` bigint(20) DEFAULT NULL,
            `is_featured` tinyint(1) NOT NULL DEFAULT 0,
            `is_active` tinyint(1) NOT NULL DEFAULT 1,
            `published_at` timestamp NULL DEFAULT NULL,
            `created_at` timestamp NULL DEFAULT NULL,
            `updated_at` timestamp NULL DEFAULT NULL,
            PRIMARY KEY (`id`),
            UNIQUE KEY `products_slug_unique` (`slug`),
            KEY `idx_products_active_published` (`is_active`, `published_at`)
        ) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci",
        "CREATE TABLE `product_bookmarks` (
            `id` bigint(20) NOT NULL AUTO_INCREMENT,
            `user_id` bigint(20) NOT NULL,
            `product_id` bigint(20) NOT NULL,
            `notes` text DEFAULT NULL,
            `created_at` timestamp NULL DEFAULT NULL,
            `updated_at` timestamp NULL DEFAULT NULL,
            PRIMARY KEY (`id`),
            UNIQUE KEY `product_bookmarks_user_product_unique` (`user_id`, `product_id`)
        ) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci",
        "CREATE TABLE `curation_scores` (
            `id` bigint(20) NOT NULL AUTO_INCREMENT,
            `product_id` bigint(20) NOT NULL,
            `score_purpose` decimal(3,1) NOT NULL DEFAULT 8.0,
            `score_craft` decimal(3,1) NOT NULL DEFAULT 8.0,
            `score_character` decimal(3,1) NOT NULL DEFAULT 8.0,
            `score_longevity` decimal(3,1) NOT NULL DEFAULT 8.0,
            `score_value` decimal(3,1) NOT NULL DEFAULT 8.0,
            `overall_score` decimal(3,1) NOT NULL DEFAULT 8.0,
            `verdict` text NOT NULL,
            `key_strengths` longtext DEFAULT NULL,
            `trade_offs` longtext DEFAULT NULL,
            `ideal_for` text NOT NULL,
            `not_recommended_for` text NOT NULL,
            `evaluation_method` varchar(255) NOT NULL DEFAULT 'lab_research',
            `tested_at` date DEFAULT NULL,
            `tested_by` varchar(255) DEFAULT NULL,
            `testing_notes` text DEFAULT NULL,
            `created_at` timestamp NULL DEFAULT NULL,
            `updated_at` timestamp NULL DEFAULT NULL,
            PRIMARY KEY (`id`),
            UNIQUE KEY `curation_scores_product_id_unique` (`product_id`)
        ) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci",
        "CREATE TABLE `product_reviews` (
            `id` bigint(20) NOT NULL AUTO_INCREMENT,
            `product_id` bigint(20) NOT NULL,
            `title` varchar(255) NOT NULL,
            `slug` varchar(255) NOT NULL,
            `headline` varchar(255) DEFAULT NULL,
            `excerpt` text DEFAULT NULL,
            `content` longtext NOT NULL,
            `verdict_summary` text DEFAULT NULL,
            `author_name` varchar(255) NOT NULL DEFAULT 'Read2Buy Editorial Team',
            `reading_time_minutes` tinyint(3) NOT NULL DEFAULT 5,
            `published_at` timestamp NULL DEFAULT NULL,
            `created_at` timestamp NULL DEFAULT NULL,
            `updated_at` timestamp NULL DEFAULT NULL,
            PRIMARY KEY (`id`),
            UNIQUE KEY `product_reviews_slug_unique` (`slug`)
        ) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci",
        "CREATE TABLE `affiliate_programs` (
            `id` bigint(20) NOT NULL AUTO_INCREMENT,
            `name` varchar(255) NOT NULL,
            `slug` varchar(255) NOT NULL,
            `network` varchar(255) DEFAULT NULL,
            `status` varchar(255) NOT NULL DEFAULT 'pending',
            `approved_channels` longtext DEFAULT NULL,
            `terms_url` varchar(255) DEFAULT NULL,
            `commission_rate_notes` text DEFAULT NULL,
            `compliance_notes` text DEFAULT NULL,
            `last_checked_at` timestamp NULL DEFAULT NULL,
            `created_at` timestamp NULL DEFAULT NULL,
            `updated_at` timestamp NULL DEFAULT NULL,
            PRIMARY KEY (`id`),
            UNIQUE KEY `affiliate_programs_slug_unique` (`slug`)
        ) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci",
        "CREATE TABLE `affiliate_offers` (
            `id` bigint(20) NOT NULL AUTO_INCREMENT,
            `product_id` bigint(20) NOT NULL,
            `affiliate_program_id` bigint(20) DEFAULT NULL,
            `platform` varchar(255) NOT NULL,
            `seller_name` varchar(255) DEFAULT NULL,
            `seller_badge` varchar(255) DEFAULT NULL,
            `affiliate_url` varchar(2048) NOT NULL,
            `disclosure_label` varchar(255) DEFAULT NULL,
            `price` decimal(12,2) DEFAULT NULL,
            `currency` varchar(16) NOT NULL DEFAULT 'USD',
            `is_active` tinyint(1) NOT NULL DEFAULT 1,
            `is_eligible` tinyint(1) NOT NULL DEFAULT 1,
            `is_primary` tinyint(1) NOT NULL DEFAULT 0,
            `last_verified_at` timestamp NULL DEFAULT NULL,
            `compliance_notes` text DEFAULT NULL,
            `created_at` timestamp NULL DEFAULT NULL,
            `updated_at` timestamp NULL DEFAULT NULL,
            PRIMARY KEY (`id`)
        ) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci",
        "CREATE TABLE `outbound_clicks` (
            `id` bigint(20) NOT NULL AUTO_INCREMENT,
            `affiliate_offer_id` bigint(20) NOT NULL,
            `product_id` bigint(20) DEFAULT NULL,
            `platform` varchar(255) NOT NULL,
            `ip_address` varchar(45) DEFAULT NULL,
            `user_agent` varchar(255) DEFAULT NULL,
            `referrer` varchar(512) DEFAULT NULL,
            `created_at` timestamp NULL DEFAULT NULL,
            `updated_at` timestamp NULL DEFAULT NULL,
            PRIMARY KEY (`id`),
            KEY `idx_clicks_offer_created` (`affiliate_offer_id`, `created_at`)
        ) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci",
        "CREATE TABLE `contents` (
            `id` bigint(20) NOT NULL AUTO_INCREMENT,
            `category_id` bigint(20) DEFAULT NULL,
            `type` varchar(255) NOT NULL DEFAULT 'guide',
            `title` varchar(255) NOT NULL,
            `slug` varchar(255) NOT NULL,
            `headline` varchar(255) DEFAULT NULL,
            `excerpt` text DEFAULT NULL,
            `body` longtext NOT NULL,
            `status` varchar(255) NOT NULL DEFAULT 'draft',
            `hero_image` varchar(255) DEFAULT NULL,
            `reading_time_minutes` smallint(5) NOT NULL DEFAULT 5,
            `published_at` timestamp NULL DEFAULT NULL,
            `meta_title` varchar(255) DEFAULT NULL,
            `meta_description` text DEFAULT NULL,
            `created_at` timestamp NULL DEFAULT NULL,
            `updated_at` timestamp NULL DEFAULT NULL,
            PRIMARY KEY (`id`),
            UNIQUE KEY `contents_slug_unique` (`slug`),
            KEY `idx_contents_type_status_published` (`type`, `status`, `published_at`)
        ) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci",
        "CREATE TABLE `content_products` (
            `id` bigint(20) NOT NULL AUTO_INCREMENT,
            `content_id` bigint(20) NOT NULL,
            `product_id` bigint(20) NOT NULL,
            `tier` varchar(255) NOT NULL DEFAULT 'balanced',
            `curation_reason` text DEFAULT NULL,
            `context_headline` varchar(255) DEFAULT NULL,
            `sort_order` smallint(5) NOT NULL DEFAULT 0,
            `created_at` timestamp NULL DEFAULT NULL,
            `updated_at` timestamp NULL DEFAULT NULL,
            PRIMARY KEY (`id`),
            UNIQUE KEY `content_products_content_product_unique` (`content_id`, `product_id`)
        ) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci",
        "CREATE TABLE `research_notes` (
            `id` bigint(20) NOT NULL AUTO_INCREMENT,
            `product_id` bigint(20) NOT NULL,
            `method` varchar(255) NOT NULL DEFAULT 'desk_research',
            `evidence_strength` varchar(255) NOT NULL DEFAULT 'moderate',
            `sources` longtext DEFAULT NULL,
            `useful_for` text DEFAULT NULL,
            `price_reasonableness` text DEFAULT NULL,
            `key_strengths` longtext DEFAULT NULL,
            `limitations` longtext DEFAULT NULL,
            `verdict` text DEFAULT NULL,
            `manufacturer_sample_brand` varchar(255) DEFAULT NULL,
            `reviewed_by` varchar(255) DEFAULT NULL,
            `reviewed_at` date DEFAULT NULL,
            `created_at` timestamp NULL DEFAULT NULL,
            `updated_at` timestamp NULL DEFAULT NULL,
            PRIMARY KEY (`id`),
            UNIQUE KEY `research_notes_product_id_unique` (`product_id`)
        ) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci",
        "CREATE TABLE `commission_entries` (
            `id` bigint(20) NOT NULL AUTO_INCREMENT,
            `affiliate_program_id` bigint(20) NOT NULL,
            `provider_ref` varchar(255) DEFAULT NULL,
            `period` varchar(255) NOT NULL,
            `status` varchar(255) NOT NULL DEFAULT 'estimated',
            `amount` bigint(20) NOT NULL DEFAULT 0,
            `currency` varchar(16) NOT NULL DEFAULT 'USD',
            `paid_at` timestamp NULL DEFAULT NULL,
            `notes` text DEFAULT NULL,
            `created_at` timestamp NULL DEFAULT NULL,
            `updated_at` timestamp NULL DEFAULT NULL,
            PRIMARY KEY (`id`)
        ) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci",
    ];

    for ddl in ddls {
        db.execute_unprepared(ddl).await.unwrap();
    }
    db.execute_unprepared("SET FOREIGN_KEY_CHECKS = 1")
        .await
        .unwrap();

    (db, guard)
}

fn test_config() -> SiteConfig {
    let manifest_dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    unsafe {
        std::env::set_var("READ2BUY_WORKSPACE_ROOT", &manifest_dir);
        std::env::set_var("STATIC_ROOT", manifest_dir.join("static"));
    }
    SiteConfig {
        app_name: "Read2Buy".into(),
        app_url: "https://read2buy.com".into(),
        app_env: "testing".into(),
        bind_addr: "127.0.0.1:9009".into(),
        database_url: "mysql://unused".into(),
        session_cookie_name: "read2buy_session".into(),
        session_lifetime_minutes: 120,
        mfa_required_for_admin: false,
        turnstile_site_key: String::new(),
        turnstile_secret_key: String::new(),
        turnstile_hostnames: vec![],
        mail_mailer: "log".into(),
        mail_host: "localhost".into(),
        mail_port: 1025,
        mail_username: None,
        mail_password: None,
        mail_encryption: "none".into(),
        mail_from_address: "editorial@read2buy.com".into(),
        mail_from_name: "Read2Buy".into(),
        media_storage_dir: manifest_dir.join("static/images").to_string_lossy().into(),
        ipaymu_env: "sandbox".into(),
        ipaymu_va: String::new(),
        ipaymu_api_key: String::new(),
        ipaymu_fee_direction: "buyer".into(),
        seo_location_min_candidates: 1,
        seo_taxonomy_min_candidates: 1,
        sitemap_max_urls_per_file: 1000,
    }
}

async fn seed_catalog(db: &DatabaseConnection) {
    let now = Utc::now();
    let bcrypt_password = "$2y$10$92IXUNpkjO0rOQ5byMi.Ye4oKoEa3Ro9llC/.og/at2.uheWG/igi";

    user::ActiveModel {
        name: Set("Editor Admin".into()),
        email: Set("admin@read2buy.com".into()),
        role: Set("Administrator".into()),
        password: Set(bcrypt_password.into()),
        created_at: Set(Some(now)),
        updated_at: Set(Some(now)),
        ..Default::default()
    }
    .insert(db)
    .await
    .unwrap();

    user::ActiveModel {
        name: Set("Regular Member".into()),
        email: Set("member@read2buy.com".into()),
        role: Set("member".into()),
        password: Set(bcrypt_password.into()),
        created_at: Set(Some(now)),
        updated_at: Set(Some(now)),
        ..Default::default()
    }
    .insert(db)
    .await
    .unwrap();

    site_setting::ActiveModel {
        key: Set("site_name".into()),
        group: Set("general".into()),
        value: Set(Some("Read2Buy.com".into())),
        created_at: Set(Some(now)),
        updated_at: Set(Some(now)),
        ..Default::default()
    }
    .insert(db)
    .await
    .unwrap();

    let cat = category::ActiveModel {
        name: Set("Ergonomic Workspaces".into()),
        slug: Set("ergonomic-workspaces".into()),
        description: Set(Some("Chairs and stands built for multi-year daily use.".into())),
        sort_order: Set(1),
        is_active: Set(true),
        created_at: Set(Some(now)),
        updated_at: Set(Some(now)),
        ..Default::default()
    }
    .insert(db)
    .await
    .unwrap();

    let col = collection::ActiveModel {
        name: Set("Focused Desk Essentials".into()),
        slug: Set("focused-desk-essentials".into()),
        tagline: Set(Some("High-durability tools for independent researchers".into())),
        sort_order: Set(1),
        is_featured: Set(true),
        is_active: Set(true),
        created_at: Set(Some(now)),
        updated_at: Set(Some(now)),
        ..Default::default()
    }
    .insert(db)
    .await
    .unwrap();

    let p1 = product::ActiveModel {
        category_id: Set(cat.id),
        collection_id: Set(Some(col.id)),
        name: Set("Steelcase Gesture Chair".into()),
        slug: Set("steelcase-gesture-chair".into()),
        brand: Set(Some("Steelcase".into())),
        tagline: Set(Some("Synchro-tilt task seating with 360 arms".into())),
        summary: Set(Some("Engineered for dynamic posture shifts across 12+ year service life.".into())),
        specifications: Set(Some(r#"{"Warranty":"12 Years","Frame":"Glass-filled Nylon"}"#.into())),
        primary_image: Set(Some("/images/landing/hero-clean.webp".into())),
        estimated_price_min: Set(Some(1299)),
        estimated_price_max: Set(Some(1499)),
        is_featured: Set(true),
        is_active: Set(true),
        published_at: Set(Some(now)),
        created_at: Set(Some(now)),
        updated_at: Set(Some(now)),
        ..Default::default()
    }
    .insert(db)
    .await
    .unwrap();

    let p2 = product::ActiveModel {
        category_id: Set(cat.id),
        collection_id: Set(Some(col.id)),
        name: Set("Roost V3 Laptop Stand".into()),
        slug: Set("roost-v3-portable-laptop-stand".into()),
        brand: Set(Some("Roost".into())),
        tagline: Set(Some("Compact carbon-fiber elevation".into())),
        summary: Set(Some("Folds to 1 inch thick for remote research kits.".into())),
        estimated_price_min: Set(Some(80)),
        estimated_price_max: Set(Some(95)),
        is_featured: Set(false),
        is_active: Set(true),
        published_at: Set(Some(now)),
        created_at: Set(Some(now)),
        updated_at: Set(Some(now)),
        ..Default::default()
    }
    .insert(db)
    .await
    .unwrap();

    curation_score::ActiveModel {
        product_id: Set(p1.id),
        score_purpose: Set(Decimal::from_str("9.5").unwrap()),
        score_craft: Set(Decimal::from_str("9.4").unwrap()),
        score_character: Set(Decimal::from_str("8.8").unwrap()),
        score_longevity: Set(Decimal::from_str("9.7").unwrap()),
        score_value: Set(Decimal::from_str("8.9").unwrap()),
        overall_score: Set(Decimal::from_str("9.3").unwrap()),
        verdict: Set("Benchmark ergonomic task chair for sustained focus.".into()),
        key_strengths: Set(Some(r#"["360-degree arm articulation","12-year commercial warranty"]"#.into())),
        trade_offs: Set(Some(r#"["Heavy frame (~78 lbs)","Firm seat pan"]"#.into())),
        ideal_for: Set("Multi-device deep-work desks".into()),
        not_recommended_for: Set("Users wanting ultra-plush lounge recline".into()),
        evaluation_method: Set("hands_on_trial".into()),
        tested_by: Set(Some("Read2Buy Ergonomics Desk".into())),
        created_at: Set(Some(now)),
        updated_at: Set(Some(now)),
        ..Default::default()
    }
    .insert(db)
    .await
    .unwrap();

    research_note::ActiveModel {
        product_id: Set(p2.id),
        method: Set("hands_on_trial".into()),
        evidence_strength: Set("high".into()),
        sources: Set(Some(r#"[{"label":"Roost Spec Sheet","url":"https://example.com/spec"}]"#.into())),
        useful_for: Set(Some("Travel setups requiring cervical alignment".into())),
        price_reasonableness: Set(Some("Strong durability per gram at $79.95".into())),
        key_strengths: Set(Some(r#"["Delrin & carbon-fiber pivots"]"#.into())),
        limitations: Set(Some(r#"["Requires external keyboard and mouse"]"#.into())),
        verdict: Set(Some("Most portable rigid stand tested.".into())),
        reviewed_by: Set(Some("K. Santoso".into())),
        created_at: Set(Some(now)),
        updated_at: Set(Some(now)),
        ..Default::default()
    }
    .insert(db)
    .await
    .unwrap();

    let prog = affiliate_program::ActiveModel {
        name: Set("Amazon Associates".into()),
        slug: Set("amazon-associates".into()),
        network: Set(Some("Amazon".into())),
        status: Set("approved".into()),
        created_at: Set(Some(now)),
        updated_at: Set(Some(now)),
        ..Default::default()
    }
    .insert(db)
    .await
    .unwrap();

    // Active eligible offer (offer id = 1)
    affiliate_offer::ActiveModel {
        product_id: Set(p2.id),
        affiliate_program_id: Set(Some(prog.id)),
        platform: Set("amazon".into()),
        seller_name: Set(Some("Roost Official Store".into())),
        affiliate_url: Set("https://www.amazon.com/dp/B01C9KG8IG?tag=read2buy-20".into()),
        price: Set(Some(Decimal::from_str("79.95").unwrap())),
        currency: Set("USD".into()),
        is_active: Set(true),
        is_eligible: Set(true),
        is_primary: Set(true),
        created_at: Set(Some(now)),
        updated_at: Set(Some(now)),
        ..Default::default()
    }
    .insert(db)
    .await
    .unwrap();

    // Inactive offer (offer id = 2)
    affiliate_offer::ActiveModel {
        product_id: Set(p1.id),
        affiliate_program_id: Set(Some(prog.id)),
        platform: Set("official_store".into()),
        seller_name: Set(Some("Steelcase Archived".into())),
        affiliate_url: Set("https://store.steelcase.com/paused".into()),
        price: Set(Some(Decimal::from_str("1399.00").unwrap())),
        currency: Set("USD".into()),
        is_active: Set(false),
        is_eligible: Set(true),
        is_primary: Set(false),
        created_at: Set(Some(now)),
        updated_at: Set(Some(now)),
        ..Default::default()
    }
    .insert(db)
    .await
    .unwrap();

    let guide = content::ActiveModel {
        category_id: Set(Some(cat.id)),
        content_type: Set("guide".into()),
        title: Set("The Ultimate Compact Desk Ergonomics Guide".into()),
        slug: Set("the-ultimate-compact-desk-ergonomics-guide".into()),
        headline: Set(Some("Building an injury-free workstation in tight spaces".into())),
        excerpt: Set(Some("Neutral wrist angles and eye-level elevation.".into())),
        body: Set("<p>Ergonomic longevity starts with neutral joint alignment.</p>".into()),
        status: Set("published".into()),
        reading_time_minutes: Set(7),
        published_at: Set(Some(now)),
        created_at: Set(Some(now)),
        updated_at: Set(Some(now)),
        ..Default::default()
    }
    .insert(db)
    .await
    .unwrap();

    content::ActiveModel {
        category_id: Set(Some(cat.id)),
        content_type: Set("story".into()),
        title: Set("Transitioning to an Independent Research Desk".into()),
        slug: Set("transitioning-to-independent-research-desk".into()),
        headline: Set(Some("Why we reject sponsored placements".into())),
        excerpt: Set(Some("Inside our independent curation desk.".into())),
        body: Set("<p>Every item enters our showroom after structured verification.</p>".into()),
        status: Set("published".into()),
        reading_time_minutes: Set(5),
        published_at: Set(Some(now)),
        created_at: Set(Some(now)),
        updated_at: Set(Some(now)),
        ..Default::default()
    }
    .insert(db)
    .await
    .unwrap();

    content::ActiveModel {
        category_id: Set(None),
        content_type: Set("blog".into()),
        title: Set("Understanding Curation Scores Methodology".into()),
        slug: Set("understanding-curation-scores-methodology".into()),
        headline: Set(Some("How five pillars become one verdict".into())),
        excerpt: Set(Some("Purpose, Craft, Character, Longevity, Value.".into())),
        body: Set("<p>We score products across five weighted dimensions.</p>".into()),
        status: Set("published".into()),
        reading_time_minutes: Set(4),
        published_at: Set(Some(now)),
        created_at: Set(Some(now)),
        updated_at: Set(Some(now)),
        ..Default::default()
    }
    .insert(db)
    .await
    .unwrap();

    content_product::ActiveModel {
        content_id: Set(guide.id),
        product_id: Set(p1.id),
        tier: Set("top_pick".into()),
        curation_reason: Set(Some("Highest long-term lumbar consistency".into())),
        context_headline: Set(Some("Best Overall Chair".into())),
        sort_order: Set(1),
        created_at: Set(Some(now)),
        updated_at: Set(Some(now)),
        ..Default::default()
    }
    .insert(db)
    .await
    .unwrap();
}

async fn send_req(
    app: &axum::Router,
    method: &str,
    uri: &str,
    cookie: Option<&str>,
    form_body: Option<String>,
) -> (StatusCode, axum::http::HeaderMap, String) {
    let mut builder = Request::builder().method(method).uri(uri);
    if let Some(c) = cookie {
        builder = builder.header(header::COOKIE, c);
    }
    let body = if let Some(b) = form_body {
        builder = builder.header(header::CONTENT_TYPE, "application/x-www-form-urlencoded");
        Body::from(b)
    } else {
        Body::empty()
    };
    let resp = app.clone().oneshot(builder.body(body).unwrap()).await.unwrap();
    let status = resp.status();
    let headers = resp.headers().clone();
    let bytes = resp.into_body().collect().await.unwrap().to_bytes();
    (status, headers, String::from_utf8_lossy(&bytes).into_owned())
}

fn extract_cookie(headers: &axum::http::HeaderMap) -> Option<String> {
    for val in headers.get_all(header::SET_COOKIE) {
        if let Ok(s) = val.to_str()
            && let Some(pair) = s.split(';').next()
            && pair.starts_with("read2buy_session=")
        {
            return Some(pair.to_string());
        }
    }
    None
}

fn extract_csrf(html: &str) -> String {
    let needle = "name=\"_token\" value=\"";
    let start = html.find(needle).expect("csrf hidden input in html") + needle.len();
    let end = html[start..].find('"').unwrap() + start;
    html[start..end].to_string()
}

fn urlenc(s: &str) -> String {
    s.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                (b as char).to_string()
            }
            b' ' => "+".to_string(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}

#[tokio::test]
async fn test_showroom_catalog_and_editorial_parity() {
    let (db, _guard) = setup_mysql_test_db().await;
    seed_catalog(&db).await;
    let state = AppState::build(db, test_config(), Some(Arc::new(MemoryMailer::new()))).unwrap();
    let app = build_router(state);

    let (st, _, body) = send_req(&app, "GET", "/", None, None).await;
    assert_eq!(st, StatusCode::OK);
    assert!(body.contains("Steelcase Gesture Chair"));
    assert!(body.contains("Roost V3 Laptop Stand"));

    let (st, _, q_body) = send_req(&app, "GET", "/?q=Steelcase", None, None).await;
    assert_eq!(st, StatusCode::OK);
    assert!(q_body.contains("Steelcase Gesture Chair"));

    let (st, _, col_body) = send_req(&app, "GET", "/collections/focused-desk-essentials", None, None).await;
    assert_eq!(st, StatusCode::OK);
    assert!(col_body.contains("Focused Desk Essentials"));

    let (st, _, p1_body) = send_req(&app, "GET", "/products/steelcase-gesture-chair", None, None).await;
    assert_eq!(st, StatusCode::OK);
    assert!(p1_body.contains("9.3"));
    assert!(p1_body.contains("application/ld+json"));

    let (st, _, p2_body) = send_req(&app, "GET", "/products/roost-v3-portable-laptop-stand", None, None).await;
    assert_eq!(st, StatusCode::OK);
    assert!(p2_body.contains("79.95"));

    for path in [
        "/guides",
        "/guides/the-ultimate-compact-desk-ergonomics-guide",
        "/stories",
        "/stories/transitioning-to-independent-research-desk",
        "/blog",
        "/blog/understanding-curation-scores-methodology",
        "/curation-standards",
        "/philosophy",
        "/about-us",
        "/contact",
        "/faq",
        "/editorial-policy",
        "/affiliate-disclosure",
        "/disclaimer",
        "/privacy-policy",
        "/terms",
        "/sitemap.xml",
    ] {
        let (st, _, b) = send_req(&app, "GET", path, None, None).await;
        assert_eq!(st, StatusCode::OK, "expected 200 on {path}, body={b}");
    }
}

#[tokio::test]
async fn test_affiliate_redirect_active_vs_inactive() {
    let (db, _guard) = setup_mysql_test_db().await;
    seed_catalog(&db).await;
    let state = AppState::build(db.clone(), test_config(), Some(Arc::new(MemoryMailer::new()))).unwrap();
    let app = build_router(state);

    // Active offer (id=1) -> 302 external redirect + logs click
    let (st, hdrs, _) = send_req(&app, "GET", "/out/1", None, None).await;
    assert_eq!(st, StatusCode::FOUND);
    assert_eq!(
        hdrs.get(header::LOCATION).unwrap().to_str().unwrap(),
        "https://www.amazon.com/dp/B01C9KG8IG?tag=read2buy-20"
    );
    let cnt_after_1 = outbound_click::Entity::find().count(&db).await.unwrap();
    assert_eq!(cnt_after_1, 1);

    // Inactive offer (id=2) -> 302 back to product page + zero new clicks
    let (st, hdrs, _) = send_req(&app, "GET", "/out/2", None, None).await;
    assert_eq!(st, StatusCode::FOUND);
    assert_eq!(
        hdrs.get(header::LOCATION).unwrap().to_str().unwrap(),
        "/products/steelcase-gesture-chair"
    );
    let cnt_after_2 = outbound_click::Entity::find().count(&db).await.unwrap();
    assert_eq!(cnt_after_2, 1);
}

#[tokio::test]
async fn test_member_bookmarks_authz_and_toggle() {
    let (db, _guard) = setup_mysql_test_db().await;
    seed_catalog(&db).await;
    let state = AppState::build(db.clone(), test_config(), Some(Arc::new(MemoryMailer::new()))).unwrap();
    let app = build_router(state);

    // Guest redirected to login
    let (st, hdrs, _) = send_req(&app, "GET", "/dashboard", None, None).await;
    assert_eq!(st, StatusCode::FOUND);
    assert_eq!(hdrs.get(header::LOCATION).unwrap().to_str().unwrap(), "/login");

    // Login as member (user id 2, $2y$ bcrypt password = "password")
    let (st, hdrs, login_html) = send_req(&app, "GET", "/login", None, None).await;
    assert_eq!(st, StatusCode::OK);
    let cookie = extract_cookie(&hdrs).unwrap();
    let csrf = extract_csrf(&login_html);
    let (st, hdrs, _) = send_req(
        &app,
        "POST",
        "/login",
        Some(&cookie),
        Some(format!(
            "_token={}&email={}&password=password",
            urlenc(&csrf),
            urlenc("member@read2buy.com")
        )),
    )
    .await;
    assert_eq!(st, StatusCode::FOUND);
    let member_cookie = extract_cookie(&hdrs).unwrap();

    // Load dashboard to grab regenerated CSRF token
    let (st, _, dash_html) = send_req(&app, "GET", "/dashboard", Some(&member_cookie), None).await;
    assert_eq!(st, StatusCode::OK);
    let m_csrf = extract_csrf(&dash_html);

    // Toggle bookmark on product 1 (creates row)
    let (st, _, _) = send_req(
        &app,
        "POST",
        "/bookmark/1",
        Some(&member_cookie),
        Some(format!("_token={}&notes=Ergonomic+pick", urlenc(&m_csrf))),
    )
    .await;
    assert_eq!(st, StatusCode::FOUND);
    assert_eq!(product_bookmark::Entity::find().count(&db).await.unwrap(), 1);

    // Login as admin (user id 1) and verify cross-user bookmark destroy is 403
    let (_, hdrs, a_html) = send_req(&app, "GET", "/login", None, None).await;
    let a_cookie0 = extract_cookie(&hdrs).unwrap();
    let a_csrf0 = extract_csrf(&a_html);
    let (_, hdrs, _) = send_req(
        &app,
        "POST",
        "/login",
        Some(&a_cookie0),
        Some(format!(
            "_token={}&email={}&password=password",
            urlenc(&a_csrf0),
            urlenc("admin@read2buy.com")
        )),
    )
    .await;
    let admin_cookie = extract_cookie(&hdrs).unwrap();
    let (_, _, dash_a) = send_req(&app, "GET", "/dashboard", Some(&admin_cookie), None).await;
    let a_csrf = extract_csrf(&dash_a);

    let (st, _, _) = send_req(
        &app,
        "DELETE",
        "/bookmark/1",
        Some(&admin_cookie),
        Some(format!("_token={}", urlenc(&a_csrf))),
    )
    .await;
    assert_eq!(st, StatusCode::FORBIDDEN);

    // Member removes own bookmark
    let (st, _, _) = send_req(
        &app,
        "POST",
        "/bookmark/1",
        Some(&member_cookie),
        Some(format!("_token={}", urlenc(&m_csrf))),
    )
    .await;
    assert_eq!(st, StatusCode::FOUND);
    assert_eq!(product_bookmark::Entity::find().count(&db).await.unwrap(), 0);
}

#[tokio::test]
async fn test_admin_access_rehash_and_crud_and_auth_flows() {
    let (db, _guard) = setup_mysql_test_db().await;
    seed_catalog(&db).await;
    let mailer = Arc::new(MemoryMailer::new());
    let state = AppState::build(db.clone(), test_config(), Some(mailer.clone())).unwrap();
    let app = build_router(state);

    // Guest -> 302 /login on /admin
    let (st, hdrs, _) = send_req(&app, "GET", "/admin", None, None).await;
    assert_eq!(st, StatusCode::FOUND);
    assert_eq!(hdrs.get(header::LOCATION).unwrap().to_str().unwrap(), "/login");

    // Member -> 403 Forbidden on /admin
    let (_, hdrs, html) = send_req(&app, "GET", "/login", None, None).await;
    let c = extract_cookie(&hdrs).unwrap();
    let csrf = extract_csrf(&html);
    let (_, hdrs, _) = send_req(
        &app,
        "POST",
        "/login",
        Some(&c),
        Some(format!(
            "_token={}&email={}&password=password",
            urlenc(&csrf),
            urlenc("member@read2buy.com")
        )),
    )
    .await;
    let m_cookie = extract_cookie(&hdrs).unwrap();
    let (st, _, _) = send_req(&app, "GET", "/admin", Some(&m_cookie), None).await;
    assert_eq!(st, StatusCode::FORBIDDEN);

    // Admin login -> upgrades $2y$ bcrypt hash to $argon2id$ + grants 200 on /admin & CRUD
    let (_, hdrs, html) = send_req(&app, "GET", "/login", None, None).await;
    let c = extract_cookie(&hdrs).unwrap();
    let csrf = extract_csrf(&html);
    let (st, hdrs, _) = send_req(
        &app,
        "POST",
        "/login",
        Some(&c),
        Some(format!(
            "_token={}&email={}&password=password",
            urlenc(&csrf),
            urlenc("admin@read2buy.com")
        )),
    )
    .await;
    assert_eq!(st, StatusCode::FOUND);
    let a_cookie = extract_cookie(&hdrs).unwrap();

    let updated_admin = user::Entity::find()
        .filter(user::Column::Email.eq("admin@read2buy.com"))
        .one(&db)
        .await
        .unwrap()
        .unwrap();
    assert!(updated_admin.password.starts_with("$argon2id$"));

    let (st, _, adm_html) = send_req(&app, "GET", "/admin", Some(&a_cookie), None).await;
    assert_eq!(st, StatusCode::OK);
    assert!(adm_html.contains("Read2Buy Admin Desk"));
    let (st, _, _) = send_req(&app, "GET", "/admin/2fa", Some(&a_cookie), None).await;
    assert_eq!(st, StatusCode::OK);

    let (st, _, create_html) = send_req(&app, "GET", "/admin/products/create", Some(&a_cookie), None).await;
    assert_eq!(st, StatusCode::OK);
    let adm_csrf = extract_csrf(&create_html);
    let (st, hdrs, _) = send_req(
        &app,
        "POST",
        "/admin/products/create",
        Some(&a_cookie),
        Some(format!(
            "_token={}&category_id=1&name=Keychron+Q1&slug=keychron-q1&brand=Keychron&tagline=CNC&summary=Solid&primary_image=&is_active=1",
            urlenc(&adm_csrf)
        )),
    )
    .await;
    assert_eq!(st, StatusCode::FOUND);
    assert_eq!(hdrs.get(header::LOCATION).unwrap().to_str().unwrap(), "/admin/products");
    assert_eq!(product::Entity::find().count(&db).await.unwrap(), 3);

    // Site customization GET + POST
    let (st, _, cust_html) = send_req(&app, "GET", "/admin/customization", Some(&a_cookie), None).await;
    assert_eq!(st, StatusCode::OK);
    let c_csrf = extract_csrf(&cust_html);
    let (st, _, _) = send_req(
        &app,
        "POST",
        "/admin/customization",
        Some(&a_cookie),
        Some(format!(
            "_token={}&site_name=Read2Buy+Desk&site_slogan=Tested&hero_headline=Read+Carefully&hero_description=Independent&contact_email=editorial%40read2buy.com&contact_whatsapp=%2B1&editorial_statement=Independent",
            urlenc(&c_csrf)
        )),
    )
    .await;
    assert_eq!(st, StatusCode::FOUND);
    let (_, _, home_html) = send_req(&app, "GET", "/", None, None).await;
    assert!(home_html.contains("Read2Buy Desk"));

    // Register + Forgot/Reset password flow
    let (st, hdrs, reg_html) = send_req(&app, "GET", "/register", None, None).await;
    assert_eq!(st, StatusCode::OK);
    let rc = extract_cookie(&hdrs).unwrap();
    let r_csrf = extract_csrf(&reg_html);
    let (st, hdrs, _) = send_req(
        &app,
        "POST",
        "/register",
        Some(&rc),
        Some(format!(
            "_token={}&name=New+User&email=new%40read2buy.com&password=secret1234&password_confirmation=secret1234",
            urlenc(&r_csrf)
        )),
    )
    .await;
    assert_eq!(st, StatusCode::FOUND);
    let new_cookie = extract_cookie(&hdrs).unwrap();

    // Logout
    let (_, _, d_html) = send_req(&app, "GET", "/dashboard", Some(&new_cookie), None).await;
    let l_csrf = extract_csrf(&d_html);
    let (st, _, _) = send_req(
        &app,
        "POST",
        "/logout",
        Some(&new_cookie),
        Some(format!("_token={}", urlenc(&l_csrf))),
    )
    .await;
    assert_eq!(st, StatusCode::FOUND);

    // Forgot password triggers mailer + reset token row
    let (st, hdrs, fg_html) = send_req(&app, "GET", "/forgot-password", None, None).await;
    assert_eq!(st, StatusCode::OK);
    let fc = extract_cookie(&hdrs).unwrap();
    let f_csrf = extract_csrf(&fg_html);
    let (st, _, _) = send_req(
        &app,
        "POST",
        "/forgot-password",
        Some(&fc),
        Some(format!("_token={}&email=new%40read2buy.com", urlenc(&f_csrf))),
    )
    .await;
    assert_eq!(st, StatusCode::FOUND);
    assert_eq!(mailer.messages().len(), 1);
    assert_eq!(password_reset_token::Entity::find().count(&db).await.unwrap(), 1);

    let mut enrolled: user::ActiveModel = updated_admin.into();
    enrolled.totp_enabled = Set(true);
    enrolled.totp_secret = Set(Some("encrypted-placeholder".into()));
    enrolled.update(&db).await.unwrap();
    let (_, hdrs, html) = send_req(&app, "GET", "/login", None, None).await;
    let fresh_cookie = extract_cookie(&hdrs).unwrap();
    let csrf = extract_csrf(&html);
    let (st, hdrs, _) = send_req(
        &app, "POST", "/login", Some(&fresh_cookie),
        Some(format!("_token={}&email=admin%40read2buy.com&password=password&remember=1", urlenc(&csrf))),
    ).await;
    assert_eq!(st, StatusCode::FOUND);
    assert_eq!(hdrs.get(header::LOCATION).unwrap().to_str().unwrap(), "/login/2fa");
    let pending_cookie = extract_cookie(&hdrs).unwrap();
    let (st, hdrs, _) = send_req(&app, "GET", "/admin", Some(&pending_cookie), None).await;
    assert_eq!(st, StatusCode::FOUND);
    assert_eq!(hdrs.get(header::LOCATION).unwrap().to_str().unwrap(), "/login");
    let (st, _, _) = send_req(&app, "GET", "/login/2fa", Some(&pending_cookie), None).await;
    assert_eq!(st, StatusCode::OK);
}
