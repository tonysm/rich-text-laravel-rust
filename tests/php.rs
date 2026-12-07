//! What the PHP package stored works here. `fixtures/generate.php` generates it.

mod common;

use laravel::Application;
use laravel::model::{create, model};
use laravel::view::Html;
use rich_text::{Attachable, AttachableModel, Content, EncryptedRichText, RenderOptions, RichTextServiceProvider};
use serde_json::Value;

#[model(morph = "App\\Models\\User")]
pub struct User {
    pub id: i64,
    pub name: String,
}

impl Attachable for User {
    fn render(&self, _: &RenderOptions) -> laravel::Result<Html> {
        Ok(Html::raw(format!("<b>{}</b>", self.name)))
    }
}

fn fixture(name: &str) -> String {
    let fixtures: Value = serde_json::from_str(include_str!("fixtures/php.json")).unwrap();

    fixtures[name].as_str().unwrap().to_owned()
}

fn create() -> Application {
    common::configure_with(RichTextServiceProvider::new().attachable::<User>())
        .with_env("APP_KEY", fixture("key"))
        .create()
}

#[laravel::test(app = create)]
async fn renders_documents() -> laravel::Result<()> {
    assert_eq!(create!(User { name: "Ana" }).await?.id, 1);

    for editor in ["trix", "lexxy"] {
        let html = Content::from_canonical(fixture(editor)).render().await?.into_string();

        assert!(html.contains("Hello <b>Ana</b>!"), "{html}");
        assert!(html.contains(r#"src="https://example.com/a.png""#), "{html}");
        assert!(html.contains("A \"cat\""), "{html}");
        assert!(!html.contains("old"), "{html}");
    }

    Ok(())
}

#[laravel::test(app = create)]
async fn sgids_are_the_same() -> laravel::Result<()> {
    assert_eq!(
        create!(User { name: "Ana" }).await?.to_rich_text_sgid(),
        fixture("sgid")
    );

    Ok(())
}

#[laravel::test(app = create)]
async fn decrypts_documents() -> laravel::Result<()> {
    let body = fixture("encrypted");
    laravel::db::query!("INSERT INTO rich_texts (record_type, record_id, field, body, created_at, updated_at) VALUES ('x', 1, 'x', {body}, '2026-01-01 00:00:00', '2026-01-01 00:00:00')")
        .insert()
        .await?;

    let text = EncryptedRichText::query().first_or_fail().await?;
    assert_eq!(text.body.decrypt()?.as_str(), "<p>secret</p>");

    Ok(())
}
