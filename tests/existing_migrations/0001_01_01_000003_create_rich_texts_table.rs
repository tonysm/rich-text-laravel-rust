use laravel::db::AnyTransaction;

/// A `rich_texts` table that isn't the package's.
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("rich_texts", |table| {
            table.id();
            table.string("existing");
        })
        .await
}
