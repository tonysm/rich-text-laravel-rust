---
name: rich-text-attachables
description: >-
  Puts models, files and embeds inside of rich text documents in a Laravel Rust app, through the rich-text-laravel
  crate. Activates when implementing Attachable, FromAttachment or AttachableModel; registering `.attachable::<T>()` or
  `.custom_attachable::<T>()`; using to_rich_text_sgid, attachables_of, attachments or galleries; writing a lexxy-prompt
  or handling lexxy:file-accept or trix-attachment-add; or when the user mentions mentions, @mentions, uploading images
  or files to the editor, galleries, embeds, link previews or SGIDs.
---

<!-- Managed by rich-text-laravel. Run `laravel rich-text:skills` to update it, and add your own skill for app-specific notes. -->

# Rich Text Attachables

A document holds attachments as `<rich-text-attachment>` tags, which are turned into HTML whenever it's rendered. An attached model is stored as a signed Global ID (SGID), so it renders as it is now, not as it was when the document was saved.

## Pick the approach

| To attach | Do |
| --- | --- |
| A model, such as a user that's mentioned | Implement `Attachable`, and register it with `.attachable::<User>()` |
| An uploaded image or file | Add an upload route and the script in `attachments.md`. No attachable is needed |
| An upload the app must track, resize or restrict | Create a model for uploads, and attach that |
| Something without a model, such as a link preview | Implement `Attachable` and `FromAttachment`, and register it with `.custom_attachable::<Embed>()` |

## Rules

- Register every attachable on the `RichTextServiceProvider` in `src/app.rs`. Documents don't find the ones that aren't registered.
- Models need nothing from the `globalid` crate: every model can have an SGID. Get it with `user.to_rich_text_sgid()`, which needs `use rich_text::AttachableModel as _;`.
- Only give users the SGIDs of models they may see. Whoever has an SGID can attach the model, and see what it renders.
- Escape what `Attachable::render` returns, by rendering a view: it's **not** sanitized. Never build it with `format!` from user input.
- `render` isn't async. Load relationships in `Attachable::load`, which receives every attached model of the type at once.
- Implement `plain_text` and `markdown` too, so that mentions don't disappear from excerpts.
- Treat a custom attachable's attributes as user input, because nothing verifies them. They're also limited to the standard ones, unless `sanitize_using` allows more.
- Validate uploads by type and size, and never accept HTML or SVG: on the app's domain, they can run scripts.
- To notify who's mentioned, call `content.attachables_of::<User>()` after saving. It has duplicates when someone is mentioned twice.

## Pitfalls

- Lexxy's `data-direct-upload-url` only works with Rails' Active Storage. Upload with `lexxy:file-accept`, as `attachments.md` shows.
- Uploading with `fetch` needs the CSRF token, from `<meta name="csrf-token">` in the layout.
- `lexxy-prompt` goes inside of a `{% call rich_text_input(..) %}` block. Trix has no prompts.
- A deleted model renders `rich-text::attachables.missing`. Override the view in `resources/views/vendor/rich-text/attachables/missing.html`.

## Docs

Find the installed docs with `node .agents/skills/rich-text-basics/scripts/docs-path.mjs`, then read `attachments.md` under that path. It has complete examples of mentions and uploads, for both editors. `testing.md` shows how to test attachments.
