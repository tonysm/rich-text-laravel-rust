# Coming from PHP

This package reads what [Rich Text Laravel](https://github.com/tonysm/rich-text-laravel) stored, and writes what it can
read, so both can share a database.

- **The key:** attachments and encrypted documents need the same `APP_KEY`. Attachments also need the same Global ID app
  name, which is `APP_NAME` by default.
- **Models:** PHP stores class names. Give your models the same name, which attachments and `rich_texts` rows refer to:

  ```rust,no_run
  use laravel::model::model;

  #[model(morph = "App\\Models\\Post")]
  pub struct Post {
      pub id: i64,
  }
  ```

- **The table:** the migration does nothing when `rich_texts` exists. Rows with a `NULL` body need
  [your own model](documents.md#uuids-and-other-keys), with an `Option<Content>`.
- **The tag:** if you called `Attachment::useTagName()`, set `RICH_TEXT_ATTACHMENT_TAG`.

## What's different

| PHP | Rust |
| --- | --- |
| `#[RichTextAttributes(['body'])]` | `#[has_rich_text]` and a `#[rich_text]` field |
| `['attribute' => true]` | A `Content` field |
| `['encrypted' => true]` | `EncryptedRichText` or `EncryptedContent` |
| `AttachableContract` | `Attachable`, registered on the service provider |
| `{!! $post->body !!}` | `body.render().await?` in the handler |
| You sanitize documents | Documents are sanitized |
| `richTextRender` | `Attachable::render` |
| `toEditorContent` | `Attachable::editor_content` |
| `RichTextLaravel::encryptUsing` | `RichTextServiceProvider::encrypt_using`, without the model and the field |

The default editor is Lexxy. Set `RICH_TEXT_EDITOR=trix` to keep Trix.

Livewire, Flux and Importmap aren't supported.
