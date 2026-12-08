# Testing

- [Saving and rendering](#saving-and-rendering)
- [Attachments](#attachments)

Documents need no special setup: submit HTML, as the editors do. Use `refresh_database()` in your
[test configuration](https://laravel.com/rust/docs/testing), which also migrates the `rich_texts` table.

## Saving and rendering

Send the document as a form field, then check the page that shows it:

```rust,ignore
use app::models::Post;
use laravel::testing::prelude::*;

#[laravel::test]
async fn posts_have_rich_text(app: Application) -> laravel::Result<()> {
    app.post("/posts")
        .form([("title", "Hello"), ("body", "<p>Hello <strong>world</strong></p>")])
        .await
        .assert_redirect();

    let post = Post::query().with(Post::body).first_or_fail().await?;
    let body = &post.body.as_ref().unwrap().body;

    assert_eq!(body.to_plain_text().await?, "Hello world");

    app.get(format!("/posts/{}", post.id))
        .await
        .assert_see_html("<strong>world</strong>");

    Ok(())
}
```

Compare the text, or a part of the HTML. The exact HTML that's stored may not be what was submitted.

This fails if a page outputs a document without rendering it, which skips sanitization:

```rust,ignore
use app::models::Post;
use laravel::model::create;
use laravel::testing::prelude::*;
use rich_text::RichText;

#[laravel::test]
async fn posts_are_sanitized(app: Application) -> laravel::Result<()> {
    let body = "<p>Hi</p><script>alert(1)</script>";
    let post = create!(Post { title: "Hello", body: RichText { body } }).await?;

    app.get(format!("/posts/{}", post.id))
        .await
        .assert_see_html("<p>Hi</p>")
        .assert_dont_see_html("alert(1)");

    Ok(())
}
```

## Attachments

Attach a model with its SGID, which is what a document has when someone picks them in the editor:

```rust,ignore
use app::models::{Post, User};
use laravel::model::create;
use laravel::testing::prelude::*;
use rich_text::{AttachableModel as _, RichText};

#[laravel::test]
async fn posts_mention_users(app: Application) -> laravel::Result<()> {
    let user = create!(User { name: "Ana" }).await?;
    let body = format!(
        r#"<p>Hi <rich-text-attachment sgid="{}"></rich-text-attachment></p>"#,
        user.to_rich_text_sgid()
    );
    let post = create!(Post { title: "Hello", body: RichText { body } }).await?;

    let mentioned = post.body.as_ref().unwrap().body.attachables_of::<User>().await?;
    assert_eq!(mentioned[0].id, user.id);

    app.get(format!("/posts/{}", post.id))
        .await
        .assert_see_html("<b>Ana</b>");

    Ok(())
}
```

If you changed `RICH_TEXT_ATTACHMENT_TAG`, use your tag.
