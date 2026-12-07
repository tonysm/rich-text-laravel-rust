# Attachments

- [Attaching models](#attaching-models)
- [Mentions](#mentions)
- [Uploads](#uploads)
- [Other attachables](#other-attachables)
- [Reading attachments](#reading-attachments)

## Attaching models

Implement `Attachable` for the model, and register it:

```rust,no_run
use laravel::model::model;
use laravel::view::{Html, data, view};
use rich_text::{Attachable, RenderOptions, RichTextServiceProvider};

#[model]
pub struct User {
    pub id: i64,
    pub name: String,
}

impl Attachable for User {
    fn render(&self, _: &RenderOptions) -> laravel::Result<Html> {
        view("users.mention", data! { name => self.name }).render()
    }

    fn plain_text(&self, _: Option<&str>) -> String {
        format!("@{}", self.name)
    }

    fn markdown(&self, _: Option<&str>) -> String {
        format!("@{}", self.name)
    }
}

let provider = RichTextServiceProvider::new().attachable::<User>();
```

A document refers to the model by a [signed Global ID](https://github.com/tonysm/globalid-laravel-rust), so users can't
attach what you didn't give them the ID of. A document renders the model as it is now. When the model was deleted, it
renders `rich-text::attachables.missing`.

`render` isn't async. To load what it needs, such as relationships, override `load`. It receives every attached model of
the type at once:

```rust,ignore
use laravel::model::ModelList as _;

impl Attachable for User {
    // ...

    async fn load(users: &mut [Self]) -> laravel::Result<()> {
        users.load_missing(User::avatar).await
    }
}
```

## Mentions

With Lexxy, a prompt suggests the users. Add it to the editor:

```html
{% from "rich-text::components" import rich_text_input %}

{% call rich_text_input(id="post_body", name="body") %}
    <lexxy-prompt trigger="@" name="mention" src="/mentions"></lexxy-prompt>
{% endcall %}
```

And respond to `/mentions` with the users that can be mentioned:

```rust,ignore
use laravel::view::{View, data, view};
use rich_text::AttachableModel as _;

pub async fn index() -> laravel::Result<View> {
    let users: Vec<(String, String)> = User::query()
        .get()
        .await?
        .iter()
        .map(|user| (user.name.clone(), user.to_rich_text_sgid()))
        .collect();

    Ok(view("mentions.index", data! { users }))
}
```

```html
{% for name, sgid in users %}
<lexxy-prompt-item search="{{ name }}" sgid="{{ sgid }}">
    <template type="menu">{{ name }}</template>
    <template type="editor">{{ name }}</template>
</lexxy-prompt-item>
{% endfor %}
```

With Trix, insert an attachment yourself. Its `sgid` is what `to_rich_text_sgid` returns:

```js
editor.editor.insertAttachment(new Trix.Attachment({ sgid, content: '<b>Ana</b>' }));
```

When a post is saved, `attachables_of` returns who it mentions:

```rust,ignore
let users = body.attachables_of::<User>().await?;
```

## Uploads

The editors accept files, and your application stores them. Respond to an upload with the file's URL:

```rust,no_run
use laravel::http::UploadedFile;
use laravel::prelude::*;
use laravel::storage;
use serde_json::{Value, json};

#[laravel::input]
#[validate(authenticated)]
pub struct NewAttachment {
    #[validate(required, mimes("image/*", "pdf"), max_kilobytes(10240))]
    pub file: UploadedFile,
}

pub async fn store(Valid(input): Valid<NewAttachment>) -> laravel::Result<Json<Value>> {
    let content_type = input.file.content_type().map(|kind| kind.to_string());
    let path = input.file.store("attachments").disk("public").await?;
    let url = storage::disk("public")?.url(&path).await?;

    Ok(Json(json!({ "url": url, "content_type": content_type })))
}
```

> [!WARNING]
> Validate the types of files you accept. A file on your domain that a browser renders as a page, such as HTML or SVG, can
> run scripts there.

Then upload files from the editor. This works with Lexxy 1.0 and with Trix 2.1. It needs
`<meta name="csrf-token" content="{{ csrf_token() }}">` in your layout.

```js
async function upload(file) {
    const body = new FormData();
    body.append('file', file);

    const response = await fetch('/attachments', {
        method: 'POST',
        headers: {
            'Accept': 'application/json',
            'X-CSRF-TOKEN': document.querySelector('meta[name="csrf-token"]').content,
        },
        body,
    });

    if (!response.ok) {
        throw new Error(`The upload failed with status ${response.status}`);
    }

    return response.json();
}

// Lexxy
document.addEventListener('lexxy:file-accept', async (event) => {
    // Lexxy would upload it to Rails...
    event.preventDefault();

    const { file } = event.detail;
    const attachment = event.target.contents.insertPendingAttachment(file);

    try {
        const { url, content_type } = await upload(file);

        attachment?.setAttributes({
            url,
            content_type,
            filename: file.name,
            byte_size: file.size,
            previewable: true,
        });
    } catch (error) {
        attachment?.remove();
        console.error(error);
    }
});

// Trix
document.addEventListener('trix-attachment-add', async ({ attachment }) => {
    if (!attachment.file) return;

    try {
        const { url } = await upload(attachment.file);

        attachment.setAttributes({ url, href: url });
    } catch (error) {
        attachment.remove();
        console.error(error);
    }
});
```

Documents render these as images, or as files when their content type is in `RichTextConfig::file_content_types`. To
render them your own way, create a model for each upload, and attach that instead: respond with its `to_rich_text_sgid`,
and set it as the attachment's `sgid` (`attachable_sgid` in Lexxy's `setAttributes`).

## Other attachables

Something that isn't a model can be built from the attachment's attributes:

```rust,no_run
use laravel::view::{Html, data, view};
use rich_text::{Attachable, AttachmentAttributes, FromAttachment, RenderOptions, RichTextServiceProvider};

pub struct Embed {
    pub href: String,
}

impl FromAttachment for Embed {
    fn from_attachment(attributes: &AttachmentAttributes) -> Option<Self> {
        if attributes.get("content-type") != Some("application/vnd.embed") {
            return None;
        }

        Some(Self { href: attributes.get("href")?.to_owned() })
    }
}

impl Attachable for Embed {
    fn render(&self, _: &RenderOptions) -> laravel::Result<Html> {
        view("embeds.show", data! { href => self.href }).render()
    }
}

let provider = RichTextServiceProvider::new().custom_attachable::<Embed>();
```

Nothing verifies these attributes, and users can send any. `url` and `href` are only safe to link to when a document is
rendered.

## Reading attachments

```rust,ignore
use rich_text::attachable::RemoteImage;

for attachment in content.attachments().await? {
    if let Some(image) = attachment.downcast_ref::<RemoteImage>() {
        println!("{}: {:?}", image.url, attachment.caption());
    }
}

for gallery in content.galleries().await? {
    println!("{} images", gallery.attachments().len());
}
```

These aren't sanitized. Escape what you put in a page.
