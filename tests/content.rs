mod common;

use common::create;
use laravel::model::{create, model};
use rich_text::{AttachmentAttributes, Content, Fragment};

#[model]
pub struct Page {
    pub id: i64,
    #[serde(skip)]
    pub body: Content,
}

#[laravel::test(app = create)]
async fn a_content_is_a_column() -> laravel::Result<()> {
    let html = r#"<p>Hi <rich-text-attachment sgid="abc"></rich-text-attachment></p>"#;
    let page = create!(Page {
        body: Content::from_canonical(html)
    })
    .await?;

    let page = Page::find(page.id).await?.unwrap();

    assert_eq!(page.body.as_str(), html);

    Ok(())
}

#[test]
fn blank_contents_are_empty() {
    assert!(Content::default().is_empty());
    assert!(Content::from_canonical(" \n").is_empty());
    assert!(!Content::from_canonical("0").is_empty());
}

#[test]
fn extracts_links() {
    let content =
        Content::from_canonical(r#"<a href="/1">a</a><br><a href="/1">b</a><a>c</a><p><a href="/2">d</a></p>"#);

    assert_eq!(content.links(), ["/1", "/2"]);
}

#[test]
fn reads_the_content_attribute_in_both_formats() {
    let content = |value: &str| AttachmentAttributes::new().with("content", value).content();

    assert_eq!(content("<p>Trix</p>").as_deref(), Some("<p>Trix</p>"));
    assert_eq!(
        content(r#""<p class=\"x\">Lexxy</p>""#).as_deref(),
        Some(r#"<p class="x">Lexxy</p>"#)
    );
    assert_eq!(content(" <b>x</b> ").as_deref(), Some("<b>x</b>"));
    assert_eq!(content("123").as_deref(), Some("123"));
    assert_eq!(content(r#"" ""#), None);
    assert_eq!(content(""), None);
    assert_eq!(AttachmentAttributes::new().content(), None);
}

#[test]
fn attributes_survive_a_round_trip() {
    let attributes = AttachmentAttributes::new()
        .with("content-type", "text/html")
        .with("content", r#"<a href="/?a=1&amp;b=2">"é"</a>"#)
        .with("caption", "old")
        .with("caption", "it's <new>");

    let fragment = Fragment::parse(&attributes.to_html("rich-text-attachment"));
    let elements = fragment.find_all("rich-text-attachment");

    assert_eq!(elements.len(), 1);
    assert_eq!(AttachmentAttributes::of(&elements[0]), attributes);
    assert_eq!(attributes.get("caption"), Some("it's <new>"));
}
