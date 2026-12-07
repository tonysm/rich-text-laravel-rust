use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("users", |table| {
            table.id();
            table.string("name");
        })
        .await?;

    tx.schema()
        .create("teams", |table| {
            table.uuid("id").primary();
            table.string("name");
        })
        .await
}
