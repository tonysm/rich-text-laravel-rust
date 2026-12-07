mod common;

use common::{configure, configure_with};
use laravel::{Application, db};
use rich_text::RichTextServiceProvider;

laravel::db::migrations!(fn existing = "tests/existing_migrations");

fn with_table() -> Application {
    configure().with_migrations(existing()).create()
}

fn without_migrations() -> Application {
    configure_with(RichTextServiceProvider::new().without_migrations()).create()
}

async fn columns() -> laravel::Result<Vec<String>> {
    let sql = db::query!("SELECT COALESCE(GROUP_CONCAT(name), '') FROM pragma_table_info('rich_texts')");
    let names = sql.scalar::<String>().await?.unwrap_or_default();

    Ok(names
        .split(',')
        .filter(|name| !name.is_empty())
        .map(ToOwned::to_owned)
        .collect())
}

#[laravel::test(app = common::create)]
async fn the_table_is_the_php_packages() -> laravel::Result<()> {
    let mut columns = columns().await?;
    columns.sort();

    assert_eq!(
        columns,
        [
            "body",
            "created_at",
            "field",
            "id",
            "record_id",
            "record_type",
            "updated_at"
        ]
    );

    Ok(())
}

#[laravel::test(app = with_table)]
async fn a_table_that_exists_is_kept() -> laravel::Result<()> {
    assert_eq!(columns().await?, ["id", "existing"]);

    Ok(())
}

#[laravel::test(app = without_migrations)]
async fn applications_can_opt_out() -> laravel::Result<()> {
    assert!(columns().await?.is_empty());

    Ok(())
}
