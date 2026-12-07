mod common;

use common::{configure, create};
use laravel::Application;
use laravel::model::{create, model, update};
use rich_text::editor::{Lexxy, Trix};
use rich_text::{Content, Editor, Fragment, Replace, RichTextServiceProvider};

#[model]
pub struct Page {
    pub id: i64,
    #[serde(skip)]
    pub body: Content,
}

struct TestEditor;

impl Editor for TestEditor {
    fn name(&self) -> &str {
        "test"
    }

    fn input_view(&self) -> &str {
        "test"
    }

    fn to_canonical(&self, fragment: Fragment) -> Fragment {
        fragment.replace("test-attachment", |_| {
            Replace::Html(r#"<rich-text-attachment sgid="test"></rich-text-attachment>"#.into())
        })
    }
}

fn with_test_editor() -> Application {
    configure()
        .with_providers(|providers| {
            providers.add(RichTextServiceProvider::new().editor(TestEditor));
        })
        .with_env("RICH_TEXT_EDITOR", "test")
        .create()
}

fn with_action_text_tag() -> Application {
    configure()
        .with_env("RICH_TEXT_ATTACHMENT_TAG", "action-text-attachment")
        .create()
}

fn canonical(html: &str) -> String {
    Content::new(html).as_str().to_owned()
}

const TRIX_IMAGE: &str = concat!(
    r#"<div>Hi <figure data-trix-attachment="{&quot;contentType&quot;:&quot;image/png&quot;,&quot;filesize&quot;:1168,"#,
    r#"&quot;previewable&quot;:true,&quot;url&quot;:&quot;/blue.png&quot;,&quot;width&quot;:null,&quot;onclick&quot;:&quot;x&quot;}" "#,
    r#"data-trix-attributes="{&quot;caption&quot;:&quot;A \&quot;blue\&quot; one&quot;,&quot;presentation&quot;:&quot;gallery&quot;}" "#,
    r#"class="attachment"><img src="/blue.png"><figcaption>A blue one</figcaption></figure></div>"#
);
const CANONICAL_IMAGE: &str = concat!(
    r#"<div>Hi <rich-text-attachment content-type="image/png" url="/blue.png" filesize="1168" previewable="true" "#,
    r#"presentation="gallery" caption="A &quot;blue&quot; one"></rich-text-attachment></div>"#
);

#[laravel::test(app = create)]
async fn canonicalizes_trix_attachments_though_lexxy_is_configured() {
    assert_eq!(canonical(TRIX_IMAGE), CANONICAL_IMAGE);
}

#[laravel::test(app = create)]
async fn canonicalizing_twice_changes_nothing() {
    assert_eq!(canonical(CANONICAL_IMAGE), CANONICAL_IMAGE);
}

#[laravel::test(app = create)]
async fn trix_attachments_with_bad_json_are_left_alone() {
    for json in ["", "{", "[]", "{}", "1"] {
        let html = format!(r#"<figure data-trix-attachment="{json}"></figure>"#);

        assert_eq!(canonical(&html), html);
    }
}

#[laravel::test(app = create)]
async fn stores_the_content_lexxy_submits_as_html() {
    assert_eq!(
        canonical(
            r#"<p><rich-text-attachment content="&quot;<b>hi</b>&quot;" content-type="text/html"></rich-text-attachment></p>"#
        ),
        canonical(
            r#"<p><rich-text-attachment content="<b>hi</b>" content-type="text/html"></rich-text-attachment></p>"#
        ),
    );
    assert!(
        !canonical(r#"<rich-text-attachment sgid="1" content="&quot;&quot;"></rich-text-attachment>"#)
            .contains("content")
    );
}

#[laravel::test(app = create)]
async fn canonicalizes_galleries() {
    let image = r#"<rich-text-attachment url="/1.png" presentation="gallery"></rich-text-attachment>"#;
    let file = r#"<rich-text-attachment url="/1.pdf"></rich-text-attachment>"#;

    assert_eq!(
        canonical(&format!(
            r#"<blockquote><div class="x" id="y">{image} {image}</div></blockquote>"#
        )),
        format!("<blockquote><div>{image} {image}</div></blockquote>")
    );

    for not_a_gallery in [
        image.to_owned(),
        format!("{image}{file}"),
        format!("{image}text{image}"),
        String::new(),
    ] {
        let html = format!(r#"<div class="x">{not_a_gallery}</div>"#);

        assert_eq!(canonical(&html), html);
    }
}

#[laravel::test(app = with_action_text_tag)]
async fn uses_the_configured_attachment_tag() {
    assert_eq!(
        canonical(TRIX_IMAGE),
        CANONICAL_IMAGE.replace("rich-text-attachment", "action-text-attachment")
    );
}

#[laravel::test(app = create)]
async fn saving_canonicalizes() -> laravel::Result<()> {
    let mut page = create!(Page { body: TRIX_IMAGE }).await?;
    assert_eq!(Page::find(page.id).await?.unwrap().body.as_str(), CANONICAL_IMAGE);

    update!(page { body: "<p>new</p>" }).await?;
    assert_eq!(Page::find(page.id).await?.unwrap().body.as_str(), "<p>new</p>");

    update!(page {
        body: TRIX_IMAGE.to_owned()
    })
    .await?;
    assert_eq!(Page::find(page.id).await?.unwrap().body.as_str(), CANONICAL_IMAGE);

    Ok(())
}

#[laravel::test(app = create)]
async fn trix_loads_canonical_attachments() {
    let editable = Trix.to_editable(Fragment::parse(CANONICAL_IMAGE));
    let figures = editable.find_all("figure");
    let json = |name| serde_json::from_str::<serde_json::Value>(&figures[0].attr(name).unwrap()).unwrap();

    assert_eq!(figures.len(), 1);
    assert_eq!(
        json("data-trix-attachment"),
        serde_json::json!({"contentType": "image/png", "url": "/blue.png", "filesize": 1168, "previewable": true})
    );
    assert_eq!(
        json("data-trix-attributes"),
        serde_json::json!({"caption": "A \"blue\" one", "presentation": "gallery"})
    );
    assert_eq!(Trix.to_canonical(editable.clone()).to_html(), CANONICAL_IMAGE);
}

#[laravel::test(app = create)]
async fn trix_casts_attributes() {
    let figure = |attribute: &str| {
        let html = format!("<rich-text-attachment {attribute}></rich-text-attachment>");
        let editable = Trix.to_editable(Fragment::parse(&html));

        editable.find_all("figure")[0].attr("data-trix-attachment").unwrap()
    };

    assert_eq!(figure(r#"previewable="1""#), r#"{"previewable":true}"#);
    assert_eq!(figure(r#"previewable="garbage""#), r#"{"previewable":false}"#);
    assert_eq!(figure(r#"filesize="3.5 MB""#), r#"{"filesize":"3.5 MB"}"#);
    assert_eq!(figure(r#"content="&quot;<b>x</b>&quot;""#), r#"{"content":"<b>x</b>"}"#);
    assert_eq!(figure(r#"invalid="x""#), "{}");
}

#[laravel::test(app = create)]
async fn lexxy_loads_content_as_json() {
    let content = |html: &str| {
        let editable = Lexxy.to_editable(Fragment::parse(html));

        editable.find_all("rich-text-attachment")[0].attr("content")
    };

    for stored in [r#"<b class='x'>hi</b>"#, r#"&quot;<b class='x'>hi</b>&quot;"#] {
        assert_eq!(
            content(&format!(
                r#"<rich-text-attachment content="{stored}"></rich-text-attachment>"#
            ))
            .as_deref(),
            Some(r#""<b class='x'>hi</b>""#)
        );
    }

    assert_eq!(
        content(r#"<rich-text-attachment url="/1.png"></rich-text-attachment>"#),
        None
    );
}

#[laravel::test(app = with_test_editor)]
async fn applications_can_register_editors() {
    assert_eq!(
        canonical("<test-attachment></test-attachment>"),
        r#"<rich-text-attachment sgid="test"></rich-text-attachment>"#
    );
    assert_eq!(canonical(TRIX_IMAGE), CANONICAL_IMAGE);
}

#[tokio::test]
async fn an_unknown_editor_fails_the_boot() {
    let app = configure().with_env("RICH_TEXT_EDITOR", "word").create();
    let error = format!("{:?}", app.boot().await.unwrap_err());

    assert!(error.contains("word") && error.contains("lexxy, trix"), "{error}");
}
