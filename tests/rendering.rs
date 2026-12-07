mod common;

use common::configure_with;
use laravel::Application;
use laravel::model::{create, model};
use laravel::view::Html;
use rich_text::{Attachable, AttachableModel, Content, RenderOptions, RichTextServiceProvider};

#[model]
pub struct User {
    pub id: i64,
    pub name: String,
}

impl Attachable for User {
    fn render(&self, _: &RenderOptions) -> laravel::Result<Html> {
        Ok(Html::raw(format!(
            "\n<b data-user onclick=\"hi()\">{}</b>\n",
            self.name
        )))
    }
}

fn provider() -> RichTextServiceProvider {
    RichTextServiceProvider::new().attachable::<User>()
}

fn create() -> Application {
    configure_with(provider()).create()
}

fn with_trix() -> Application {
    configure_with(provider()).with_env("RICH_TEXT_EDITOR", "trix").create()
}

fn with_video() -> Application {
    configure_with(provider().sanitize_using(|builder| {
        builder.tags(["video"].into()).add_tag_attributes("video", ["src"]);
    }))
    .create()
}

async fn render(html: &str) -> String {
    let html = Content::from_canonical(html).render().await.unwrap().into_string();

    html.trim()
        .strip_prefix(r#"<div class="lexxy-content">"#)
        .and_then(|html| html.strip_suffix("</div>"))
        .unwrap_or_else(|| panic!("{html}"))
        .to_owned()
}

/// A document with HTML in a `content` attribute.
fn content_attachment(html: &str) -> String {
    let html = html.replace('&', "&amp;").replace('"', "&quot;");

    format!(r#"<rich-text-attachment content-type="text/html" content="{html}"></rich-text-attachment>"#)
}

#[laravel::test(app = create)]
async fn renders_documents() {
    for html in [
        "",
        "<h1>Hi</h1><p>a <strong>b</strong> <em>c</em> <s>d</s><br>🎉 &lt;e&gt;</p>",
        r#"<pre data-language="rust">fn main() {}</pre>"#,
        r#"<p><mark style="color:red">x</mark></p>"#,
        "<table><tbody><tr><th>a</th><td>b</td></tr></tbody></table>",
    ] {
        assert_eq!(render(html).await, html);
    }
}

#[laravel::test(app = create)]
async fn renders_models_inline_without_sanitizing_them() -> laravel::Result<()> {
    let sgid = create!(User { name: "Ana" }).await?.to_rich_text_sgid();

    assert_eq!(
        render(&format!(
            r#"<p>Hi <rich-text-attachment sgid="{sgid}"></rich-text-attachment>!</p>"#
        ))
        .await,
        r#"<p>Hi <b data-user="" onclick="hi()">Ana</b>!</p>"#
    );

    Ok(())
}

#[laravel::test(app = create)]
async fn renders_galleries() {
    let image =
        r#"<rich-text-attachment content-type="image/png" url="/a.png" presentation="gallery"></rich-text-attachment>"#;
    let html = render(&format!("<div>{image}{image}</div><p>{image}</p>")).await;

    assert!(
        html.starts_with(r#"<div class="attachment-gallery attachment-gallery--2"><figure"#),
        "{html}"
    );
    assert_eq!(html.matches("<img").count(), 3);
    assert_eq!(html.matches("data-trix-attributes").count(), 2);
    assert!(!html.contains("rich-text"), "{html}");
}

#[laravel::test(app = create)]
async fn documents_cant_run_scripts() {
    for attack in [
        "<script>alert(1)</script>",
        "<img src=x onerror=alert(1)>",
        "<a href=\"javascript:alert(1)\">x</a>",
        "<a href=\" java\tscript:alert(1)\">x</a>",
        "<iframe srcdoc=\"<script>alert(1)</script>\"></iframe>",
        "<svg><animate onbegin=alert(1)></svg>",
        "<math><mtext><style><img src=x onerror=alert(1)></style></mtext></math>",
        "<form action=\"javascript:alert(1)\"><button>x</button></form>",
        "<p style=\"background:url(javascript:alert(1))\">x</p>",
        "<rich-text-attachment onclick=\"alert(1)\"></rich-text-attachment>",
    ] {
        let json = serde_json::to_string(attack).unwrap();

        for html in [attack.to_owned(), content_attachment(attack), content_attachment(&json)] {
            let content = Content::from_canonical(&html);

            for rendered in [
                content.render().await.unwrap().into_string(),
                content.to_editor_html().await.unwrap(),
            ] {
                for bad in ["alert", "javascript", "onerror", "onclick", "onbegin", "script"] {
                    assert!(!rendered.contains(bad), "{html}\n{rendered}");
                }
            }
        }
    }
}

#[laravel::test(app = create)]
async fn attachments_cant_link_to_scripts() {
    for url in [
        "javascript:alert(1)",
        " JavaScript:alert(1)",
        "java\nscript:alert(1)",
        "\u{1}javascript:alert(1)",
        "data:text/html,x",
    ] {
        for kind in ["application/pdf", "image/png"] {
            let html = format!(
                r#"<rich-text-attachment content-type="{kind}" url="{url}" href="{url}"></rich-text-attachment>"#
            );
            let content = Content::from_canonical(html);

            for rendered in [
                content.render().await.unwrap().into_string(),
                content.to_editor_html().await.unwrap(),
            ] {
                assert!(!rendered.contains("alert") && !rendered.contains("data:"), "{rendered}");
            }
        }
    }

    for url in ["https://example.com/a.pdf", "/a.pdf", "a.pdf", "//example.com/a.pdf"] {
        let html = render(&format!(
            r#"<rich-text-attachment content-type="application/pdf" url="{url}"></rich-text-attachment>"#
        ))
        .await;

        assert!(html.contains(&format!(r#"href="{url}""#)), "{html}");
    }
}

#[laravel::test(app = create)]
async fn renders_content_attachments() {
    let expected = r#"<figure class="attachment attachment--content"><b class="x">hi</b></figure>"#;

    assert_eq!(render(&content_attachment(r#"<b class="x">hi</b>"#)).await, expected);
    assert_eq!(
        render(&content_attachment(r#""<b class=\"x\">hi</b>""#)).await,
        expected
    );
}

#[laravel::test(app = create)]
async fn renders_unsanitized_when_asked_to() -> laravel::Result<()> {
    let html = Content::from_canonical("<p onclick=\"x()\">x</p>")
        .render_unsanitized()
        .await?;

    assert!(html.as_str().contains("onclick"));

    Ok(())
}

#[laravel::test(app = with_video)]
async fn applications_can_allow_other_html() {
    let image = r#"<rich-text-attachment content-type="image/png" url="/a.png"></rich-text-attachment>"#;

    assert_eq!(
        render(r#"<p>x</p><video src="/a.mp4"></video>"#).await,
        r#"x<video src="/a.mp4"></video>"#
    );
    assert!(render(image).await.contains("<img"));
}

#[laravel::test(app = create)]
async fn lexxy_loads_attachments() -> laravel::Result<()> {
    let sgid = create!(User { name: "Ana" }).await?.to_rich_text_sgid();
    let image = r#"<rich-text-attachment content-type="image/png" url="/a.png"></rich-text-attachment>"#;
    let html = format!(r#"<p>Hi <rich-text-attachment sgid="{sgid}"></rich-text-attachment></p>{image}"#);

    let editable = Content::from_canonical(&html).to_editor_html().await?;

    assert_eq!(
        editable,
        format!(
            r#"<p>Hi <rich-text-attachment sgid="{sgid}" content="{}" content-type="application/octet-stream"></rich-text-attachment></p>{image}"#,
            r#"&quot;&lt;b data-user onclick=\&quot;hi()\&quot;&gt;Ana&lt;/b&gt;&quot;"#
        )
    );
    // And what it loads is what it saves...
    assert_eq!(
        Content::new(&editable).as_str(),
        html.replace(
            &format!(r#"sgid="{sgid}""#),
            &format!(r#"sgid="{sgid}" content-type="application/octet-stream""#)
        )
    );

    Ok(())
}

#[laravel::test(app = with_trix)]
async fn trix_loads_attachments() -> laravel::Result<()> {
    let sgid = create!(User { name: "Ana" }).await?.to_rich_text_sgid();
    let html = format!(r#"<div><rich-text-attachment sgid="{sgid}" caption="x"></rich-text-attachment></div>"#);

    let editable = Content::from_canonical(&html).to_editor_html().await?;

    assert!(editable.contains("<figure data-trix-attachment="), "{editable}");
    assert!(editable.contains("data-user"), "{editable}");
    assert!(
        Content::from_canonical("x")
            .render()
            .await?
            .as_str()
            .contains("trix-content")
    );
    assert!(Content::new(&editable).as_str().contains(&sgid));
    assert!(!Content::new(&editable).as_str().contains("data-user"));

    Ok(())
}

#[laravel::test(app = create)]
async fn documents_cant_choose_another_attachment() {
    let html = r#"<rich-text-attachment data-rich-text-index="9" content-type="image/png" url="/a.png"></rich-text-attachment>"#;

    assert!(render(html).await.contains("/a.png"));
    assert!(
        !Content::from_canonical(html)
            .to_editor_html()
            .await
            .unwrap()
            .contains("index")
    );
}

#[test]
fn handlers_can_await_rendering() {
    fn assert_send<T: Send>(_: T) {}

    let content = Content::default();
    assert_send(content.render());
    assert_send(content.to_editor_html());
}

#[laravel::test(app = create)]
async fn images_keep_their_alt_text() -> laravel::Result<()> {
    let html = r#"<rich-text-attachment content-type="image/png" url="/a.png" alt="A &quot;cat&quot;"></rich-text-attachment>"#;
    let content = Content::new(html);

    assert!(render(content.as_str()).await.contains(r#"alt="A &quot;cat&quot;""#));
    assert_eq!(Content::new(&content.to_editor_html().await?), content);
    assert_eq!(content.to_markdown().await?, "![A \"cat\"](/a.png)");

    Ok(())
}
