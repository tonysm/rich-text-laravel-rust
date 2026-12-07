# Documents

- [Storing documents](#storing-documents)
- [Rendering](#rendering)
- [Sanitization](#sanitization)
- [Plain text and Markdown](#plain-text-and-markdown)
- [Links](#links)
- [Encryption](#encryption)

## Storing documents

### In the `rich_texts` table

`#[has_rich_text]` goes above `#[model]`. Each `#[rich_text]` field becomes a relationship, which you load like any other:

```rust,no_run
use laravel::model::{HasOne, model};
use laravel::time::Timestamp;
use rich_text::{RichText, has_rich_text};

#[has_rich_text]
#[model]
pub struct Post {
    pub id: i64,
    pub title: String,
    #[rich_text]
    pub body: HasOne<Option<RichText>>,
    pub updated_at: Timestamp,
}

async fn example() -> laravel::Result<()> {
    let posts = Post::query().with(Post::body).get().await?;

    Ok(())
}
```

Each field also gets a method that saves it. It creates or updates the row, sets the model's `updated_at`, and loads the
relationship:

```rust,ignore
async fn save(post: &mut Post, html: &str) -> laravel::Result<()> {
    post.update_body(html).await
}
```

Deleting a model doesn't delete its rich text.

### In a column

A `Content` field is a column of the model's own table, a `long_text` one:

```rust,no_run
use laravel::model::{create, model, update};
use rich_text::Content;

#[model]
pub struct Post {
    pub id: i64,
    #[serde(skip)]
    pub body: Content,
}

async fn example(html: &str) -> laravel::Result<()> {
    let mut post = create!(Post { body: html }).await?;
    update!(post { body: "<p>Hi</p>" }).await?;

    Ok(())
}
```

`Content` isn't serializable, because it isn't sanitized, so the field needs `#[serde(skip)]`. An `Option<Content>` column
takes a `Content`, as in `create!(Post { body: Content::new(html) })`, instead of a string.

### UUIDs and other keys

`RichText` belongs to models with `i64` keys. For other keys, declare a model of your own for the table, and name it in
your `#[rich_text]` fields:

```rust,no_run
use laravel::model::model;
use laravel::str::Uuid;
use laravel::time::Timestamp;
use rich_text::{Content, RichTextServiceProvider};

#[model(table = "rich_texts")]
pub struct RichText {
    pub id: i64,
    pub record_type: String,
    pub record_id: Uuid,
    pub field: String,
    #[serde(skip)]
    pub body: Content,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

// Create the table in a migration of yours, with `table.uuid_morphs("record")`...
let provider = RichTextServiceProvider::new().without_migrations();
```

## Rendering

`render` returns sanitized `Html`, with what's attached:

```rust,ignore
use laravel::view::{View, data, view};

async fn show(body: Content) -> laravel::Result<View> {
    let html = body.render().await?;

    Ok(view("posts.show", data! {}).with_html("body", html))
}
```

The models that are attached are loaded with one query per model. Override the package's views by placing yours in
`resources/views/vendor/rich-text`, such as `resources/views/vendor/rich-text/content.html`.

To edit a document, give the editor what `to_editor_html` returns. See [editors](editors.md#the-input).

## Sanitization

Documents are sanitized with [ammonia](https://docs.rs/ammonia) when they're rendered, for readers and for editors. What
your attachables render isn't sanitized. To allow more HTML:

```rust,no_run
use rich_text::RichTextServiceProvider;

let provider = RichTextServiceProvider::new().sanitize_using(|builder| {
    builder.add_tags(["video"]).add_tag_attributes("video", ["src", "controls"]);
});
```

`render_unsanitized` skips it. Whoever writes a document can then run scripts in its readers' browsers.

## Plain text and Markdown

```rust,ignore
let text = content.to_plain_text().await?;
let markdown = content.to_markdown().await?;
```

Neither is safe to put in a page as HTML. Text like `<b>` is as its author typed it.

## Links

```rust
use rich_text::Content;

let content = Content::from_canonical(r#"<a href="https://laravel.com">Laravel</a>"#);

assert_eq!(content.links(), ["https://laravel.com"]);
```

## Encryption

Use `EncryptedRichText` instead of `RichText`, or `EncryptedContent` instead of `Content`:

```rust,no_run
use laravel::model::{HasOne, model};
use laravel::view::Html;
use rich_text::{EncryptedRichText, has_rich_text};

#[has_rich_text]
#[model]
pub struct Patient {
    pub id: i64,
    #[rich_text]
    pub notes: HasOne<Option<EncryptedRichText>>,
}

async fn notes(patient: &Patient) -> laravel::Result<Html> {
    match &*patient.notes {
        Some(notes) => notes.body.decrypt()?.render().await,
        None => Ok(Html::raw("")),
    }
}
```

Documents are encrypted with your `APP_KEY`, and can still be decrypted with your `APP_PREVIOUS_KEYS`. To encrypt them
another way, implement `rich_text::Cipher` and register it with `RichTextServiceProvider::encrypt_using`.
