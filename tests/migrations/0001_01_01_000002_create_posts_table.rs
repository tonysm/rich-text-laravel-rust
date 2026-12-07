use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    for name in ["posts", "comments"] {
        tx.schema()
            .create(name, |table| {
                table.id();
                table.string("title");
                table.timestamps();
            })
            .await?;
    }

    tx.schema()
        .create("uuid_rich_texts", |table| {
            table.id();
            table.uuid_morphs("record");
            table.string("field");
            table.long_text("body").nullable();
            table.timestamps();

            table.unique(["field", "record_type", "record_id"]);
        })
        .await
}
