use read2buy::entities::{category, content, product};
use sea_orm::{
    ActiveModelTrait, ConnectOptions, ConnectionTrait, Database, DbBackend, EntityTrait, Schema,
    Set,
};

#[tokio::test]
async fn sqlite_catalog_rows_decode() {
    let mut options = ConnectOptions::new("sqlite::memory:");
    options.max_connections(1);
    let db = Database::connect(options).await.unwrap();
    let schema = Schema::new(DbBackend::Sqlite);
    for statement in [
        schema.create_table_from_entity(category::Entity),
        schema.create_table_from_entity(product::Entity),
        schema.create_table_from_entity(content::Entity),
    ] {
        db.execute(db.get_database_backend().build(&statement))
            .await
            .unwrap();
    }

    let cat = category::ActiveModel {
        name: Set("Workspace".into()),
        slug: Set("workspace".into()),
        sort_order: Set(1),
        is_active: Set(true),
        ..Default::default()
    }
    .insert(&db)
    .await
    .unwrap();
    product::ActiveModel {
        category_id: Set(cat.id),
        name: Set("Desk lamp".into()),
        slug: Set("desk-lamp".into()),
        is_featured: Set(true),
        is_active: Set(true),
        ..Default::default()
    }
    .insert(&db)
    .await
    .unwrap();
    content::ActiveModel {
        content_type: Set("guide".into()),
        title: Set("Lighting guide".into()),
        slug: Set("lighting-guide".into()),
        body: Set("Guide body".into()),
        status: Set("published".into()),
        reading_time_minutes: Set(5),
        ..Default::default()
    }
    .insert(&db)
    .await
    .unwrap();

    assert_eq!(category::Entity::find().all(&db).await.unwrap().len(), 1);
    assert_eq!(product::Entity::find().all(&db).await.unwrap().len(), 1);
    assert_eq!(content::Entity::find().all(&db).await.unwrap().len(), 1);
}
