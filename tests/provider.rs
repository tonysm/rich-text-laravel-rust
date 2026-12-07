mod common;

use common::{configure, create};
use rich_text::RichTextConfig;

#[laravel::test(app = create)]
async fn has_defaults() {
    let config = laravel::config();
    let config = config.section::<RichTextConfig>();

    assert_eq!(config.attachment_tag, "rich-text-attachment");
    assert!(config.file_content_types.contains(&"application/pdf".to_owned()));
}

#[tokio::test]
async fn the_attachment_tag_can_be_changed() {
    let app = configure()
        .with_env("RICH_TEXT_ATTACHMENT_TAG", "action-text-attachment")
        .create();

    assert_eq!(
        app.config().section::<RichTextConfig>().attachment_tag,
        "action-text-attachment"
    );
}

#[tokio::test]
async fn an_invalid_attachment_tag_fails_the_boot() {
    for tag in ["attachment", "Rich-Text", "1-tag", "rich text-x", "a-b><script"] {
        let app = configure().with_env("RICH_TEXT_ATTACHMENT_TAG", tag).create();
        let error = app.boot().await.unwrap_err();

        assert!(format!("{error:?}").contains(tag), "{error:?}");
    }
}
