## Rich Text Laravel

- This app stores and renders rich text through the `rich-text-laravel` crate, imported as `rich_text`. Documents are edited with Lexxy or Trix, whichever `RICH_TEXT_EDITOR` names (Lexxy by default).
- IMPORTANT: Activate the `rich-text-basics` skill when adding a rich text field to a model, or when saving, rendering, editing, converting, encrypting or testing documents.
- IMPORTANT: Activate the `rich-text-attachables` skill for what goes inside documents: mentions, uploads, galleries, embeds and other attachments.
- rich-text-laravel manages its `.agents/skills/rich-text-*` skills and this section: run `laravel rich-text:skills` to update them after `cargo update`, instead of editing them.
