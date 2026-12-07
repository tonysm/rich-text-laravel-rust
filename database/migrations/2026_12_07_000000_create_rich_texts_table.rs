use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    // The PHP package may have created it...
    if tx.schema().has_table("rich_texts").await? {
        return Ok(());
    }

    tx.schema()
        .create("rich_texts", |table| {
            table.id();
            table.morphs("record");
            table.string("field");
            table.long_text("body").nullable();
            table.timestamps();

            table.unique(["field", "record_type", "record_id"]);
        })
        .await
}
