---
name: rich-text-basics
description: >-
  Rich text in a Laravel Rust app through the rich-text-laravel crate (`use rich_text::…`). Activates when adding a
  rich text field to a model; using #[has_rich_text], #[rich_text], RichText, EncryptedRichText, Content,
  EncryptedContent or RichTextServiceProvider; calling render, to_editor_html, to_plain_text or to_markdown; using
  rich_text_input or rich_text_styles in templates; running `laravel rich-text:install`; testing documents; or when the
  user mentions rich text, a WYSIWYG editor, Lexxy, Trix or Action Text.
---

<!-- Managed by rich-text-laravel. Run `laravel rich-text:skills` to update it, and add your own skill for app-specific notes. -->

# Rich Text Basics

A document is HTML that's stored without anything specific to an editor. The server converts it when it's saved, and renders it one way for readers and another for the editor.

Activate `rich-text-attachables` for mentions, uploads and other things inside of documents.

## Pick the storage

| Field | When |
| --- | --- |
| `#[rich_text] body: HasOne<Option<RichText>>` | By default. It's stored in the `rich_texts` table, so the model's table needs no column |
| `body: Content`, with `#[serde(skip)]` | When the document belongs in a `long_text` column of the model's own table |
| `EncryptedRichText`, `EncryptedContent` | When it must be encrypted |

Models with UUID or ULID keys can't use the crate's `RichText`. Read `documents.md` before adding a field to one.

## Pick the output

| Method | For |
| --- | --- |
| `content.render().await?` | Readers. It returns sanitized `Html`, which the handler passes to the view with `.with_html("body", html)` |
| `content.to_editor_html().await?` | The editor: the `value` of `rich_text_input` |
| `content.to_plain_text().await?` | Excerpts, search and notifications. Views must escape it |
| `content.to_markdown().await?` | Markdown, such as for LLMs. Views must escape it |

## Rules

- Write `#[has_rich_text]` **above** `#[model]`.
- Create the document with its model, as in `create!(Post { title, body: RichText { body: html } })`, and change it with the generated `post.update_body(&html).await?`.
- Load the relationship before reading it, with `Post::query().with(Post::body)` or `post.load(Post::body).await?`. Reading it unloaded panics. For lists, always use `with`, to avoid a query per model.
- Handle the `None` of `HasOne<Option<RichText>>`: a model may have no document.
- Render in the handler, not in the view: the methods are async, and documents aren't serializable.
- Never output a document with the `safe` filter or `Html::raw`, such as from `as_str()`: what's stored isn't sanitized. `render` sanitizes it, so don't sanitize it again.
- Don't use `render_unsanitized`, or allow more HTML with `sanitize_using`, unless the user asks for it.
- Validate the document's size with `max_length`.
- Refill the editor after a failed validation: `value=old("body", body)`.
- With Inertia, pass the same HTML as props, and render the editor's element in the component.
- Register only `RichTextServiceProvider`, once. It sets up Global ID too.

## Pitfalls

- The PHP package's API (`$richTextAttributes`, `richTextRender`, `toEditorHtml`) and Rails' (`rich_text_area`, `with_rich_text_body`) don't exist here. Check the docs instead of guessing.
- An editor that doesn't show up usually means that `laravel rich-text:install` didn't run, or that Vite isn't running.
- An error about the `rich_texts` table means that `laravel migrate` didn't run.
- Deleting a model doesn't delete its rich text.

## Docs

The docs ship with the installed crate, so they match its version. Find them with:

```sh
node .agents/skills/rich-text-basics/scripts/docs-path.mjs
```

Then read, under that path:

| Guide | Covers |
| --- | --- |
| `documents.md` | Storing, rendering, sanitizing, converting and encrypting documents, and models with UUIDs |
| `editors.md` | The input, the styles, configuration, `rich-text:install` and custom editors |
| `attachments.md` | Mentions, uploads, galleries and other attachables |
| `testing.md` | Testing handlers that save and render documents |
| `php.md` | Sharing a database with, or moving from, the PHP package |
