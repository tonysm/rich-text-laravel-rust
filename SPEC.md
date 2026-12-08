# Rich Text for Laravel Rust — Specification

This crate brings rich text to [Laravel Rust](https://laravel.com/rust) applications, with the
[Lexxy](https://github.com/basecamp/lexxy) and [Trix](https://trix-editor.org) editors. It's a rewrite of the PHP
[`tonysm/rich-text-laravel`](https://github.com/tonysm/rich-text-laravel) package, keeping what makes sense in Rust.

This document records every design decision. Each pull request in the [delivery plan](#15-delivery-plan) implements one
or more sections. Signatures are the intended shape and may gain bounds or lifetimes when they're implemented.

## Contents

1. [Goals and non-goals](#1-goals-and-non-goals)
2. [Package shape](#2-package-shape)
3. [The canonical format](#3-the-canonical-format)
4. [`Content` and `Fragment`](#4-content-and-fragment)
5. [Saving](#5-saving)
6. [Editors](#6-editors)
7. [Attachables](#7-attachables)
8. [Rendering](#8-rendering)
9. [Sanitization](#9-sanitization)
10. [Plain text and Markdown](#10-plain-text-and-markdown)
11. [Models](#11-models)
12. [Encryption](#12-encryption)
13. [Frontend](#13-frontend)
14. [Testing](#14-testing)
15. [Delivery plan](#15-delivery-plan)
16. [Later](#16-later)

---

## 1. Goals and non-goals

**Goals**

- The API reads like idiomatic Laravel Rust. Extension points are traits registered on the service provider. There are
  no facades and no mutable statics.
- **A PHP app and a Rust app can share a database.** Each reads what the other writes: the `rich_texts` table, the
  canonical HTML, encrypted bodies and attachment SGIDs.
- Both editors are supported. Lexxy is the default.
- Safe by default: rendered HTML is sanitized.

**Non-goals**

- Byte-identical HTML. libxml2 and an HTML5 parser serialize differently, and nothing depends on it.
- Livewire, Flux, importmap and React components.
- The PHP package's deprecated `*Trix*` aliases.
- Handling uploads. Applications own that, as in PHP. The docs show how, along with mentions.

**Differences from the PHP package**

| PHP | Here | Why |
| --- | --- | --- |
| The configured editor parses submitted HTML | Every registered editor does ([§5](#5-saving)) | Switching editors can't corrupt documents |
| `{!! $post->body !!}` queries while rendering | `render().await?` in the handler ([§8](#8-rendering)) | Templates are synchronous |
| One query per attachment | One query per attachable model | Loading is a separate step |
| Attachables are found by class name | Attachables are registered ([§7](#7-attachables)) | SGIDs are located by static type |
| Sanitizing is up to the app | On by default ([§9](#9-sanitization)) | Safety |
| Minification does nothing, by accident | It drops redundant `content` ([§5](#5-saving)) | The model is the source of truth |
| `config('rich-text-laravel.model')` | The field's type ([§11.3](#113-bringing-your-own-model)) | Types |

---

## 2. Package shape

### 2.1 Crate

- Package `rich-text-laravel`, `[lib] name = "rich_text"`.
- `laravel-rust` 0.2 with `default-features = false, features = ["database"]`, and `globalid-laravel` 0.1. Template
  support is compiled only when the application has the `minijinja` engine, or as a feature of this crate if that can't
  be detected. Tests add `database-sqlite` and `minijinja`.
- `ammonia` for sanitizing. The DOM comes from a crate built on `html5ever`, which `ammonia` already uses. It's private,
  behind `Fragment`.
- `rich-text-laravel-macros`, a proc-macro crate in the workspace, for `#[has_rich_text]`.
- The crate doesn't implement `laravel::db::Decode` by hand. Its row argument is being renamed upstream (`AnyRow` in
  0.2.0, `Row` after), so column types derive `Newtype`, which works with both.

### 2.2 Service provider

```rust
Application::configure()
    .with_providers(|providers| {
        providers.add(
            RichTextServiceProvider::new()
                .attachable::<User>()
                .custom_attachable::<OpengraphEmbed>(),
        );
    });
```

The provider also runs `GlobalIdServiceProvider`'s hooks, so it's the only one that applications have to add. They may
add `GlobalIdServiceProvider` as well, in any order. An application's own `Locators`, from `with_services` or from a
provider added after this one, replace the empty ones. Every model is locatable, so an attachable model needs nothing
from `globalid`.

| Method | Section |
| --- | --- |
| `.attachable::<T>()`, `.custom_attachable::<T>()` | [§7](#7-attachables) |
| `.editor(impl Editor)` | [§6](#6-editors) |
| `.encrypt_using(impl Cipher)` | [§12](#12-encryption) |
| `.sanitize_using(fn(&mut ammonia::Builder))` | [§9](#9-sanitization) |
| `.without_migrations()` | [§11.4](#114-migration) |

The registrations are stored as a private config section with `config.set(..)`. That keeps them per application, so
tests don't share state, and makes them readable synchronously through `laravel::config()`, which saving needs.

### 2.3 Configuration

| `RichTextConfig` field | Environment | Default |
| --- | --- | --- |
| `editor` | `RICH_TEXT_EDITOR` | `lexxy` |
| `attachment_tag` | `RICH_TEXT_ATTACHMENT_TAG` | `rich-text-attachment` |
| `file_content_types` | — | The PHP package's `supported_files_content_types` |

`attachment_tag` replaces PHP's `Attachment::useTagName()`. It applies to saving, rendering and sanitizing. Lexxy keeps
its own copy in JavaScript, so changing it later means updating both ([§13.3](#133-rich-textinstall)).

`boot` fails, naming the bad value, when:

- `editor` isn't the name of a registered editor
- `attachment_tag` isn't a valid custom element name (lowercase, with a hyphen)

---

## 3. The canonical format

The canonical document is what's stored: HTML in which every attachment is an attachment tag.

```html
<p>Hello <rich-text-attachment sgid="eyJz…--3f2a…" content-type="application/octet-stream"></rich-text-attachment></p>
```

- **Attributes:** `sgid`, `content-type`, `url`, `href`, `filename`, `filesize`, `width`, `height`, `previewable`,
  `presentation`, `alt`, `caption`, `content`.
- **SGIDs** are signed for the purpose `rich-text-laravel` and never expire, as in PHP.
- **`content`** is read in both formats PHP stored: raw HTML (from Trix) and HTML encoded as a JSON string (from Lexxy).
  A value that parses as a JSON string is the second.
- **A gallery** is a `div` holding more than one attachment with `presentation="gallery"`, and nothing else but
  whitespace.

### 3.1 Sharing a database with PHP

Both apps need the same `APP_KEY` and the same GlobalID app name. PHP stores class names unless it has a morph map, so
a model is given the name PHP uses:

```rust
#[model(morph = "App\\Models\\Post")]
pub struct Post { .. }
```

That covers both `rich_texts.record_type` and attachment SGIDs.

---

## 4. `Content` and `Fragment`

`Content` is a canonical document. It's a `Newtype` over `String`, so it's a model column, and it's parsed only when
something needs the DOM.

```rust
let content = Content::new(html);        // canonicalizes (§5)
let content = Content::from_canonical(html);   // trusts that it's canonical already, as a database read does

content.as_str();                        // the canonical HTML, unsanitized
content.is_empty();
content.links();                         // Vec<String>, unique, in order
content.fragment();                      // Fragment
content.attachments().await?;            // Vec<Attachment>, attachables resolved (§7.3)
content.attachables_of::<User>().await?; // Vec<User>
content.galleries().await?;              // Vec<AttachmentGallery>
content.render().await?;                 // Html (§8)
content.to_editor_html().await?;         // String (§6)
content.to_plain_text().await?;          // String (§10)
content.to_markdown().await?;            // String (§10)
```

- `Content` implements neither `Serialize` nor `Display`. Either would let unsanitized HTML reach an Inertia page or a
  template unnoticed. Model fields need `#[serde(skip)]`, as with the framework's `Encrypted`.
- `galleryAttachments()` from PHP is `galleries()` flattened, so it has no method.

`Fragment` is parsed HTML. It's public because custom editors use it. Its surface is small and never names the parser:
parse, serialize, find and replace elements by CSS selector, and read and write an element's attributes.

---

## 5. Saving

A `Content` column accepts `String`, `&String`, `&str` and `Content`. Text is canonicalized as it's written, through
the framework's `FillValue`:

1. Every registered editor's `to_canonical` runs, in registration order, with the built-in editors first. Trix turns
   `data-trix-attachment` figures into attachment tags. Lexxy submits them already.
2. `content` is stored as HTML, decoding the JSON string that Lexxy submits. The PHP package encodes whatever it
   stored when it loads a document into Lexxy, so this is the format that survives a round trip through it.
3. Attachments are minified. `content` is removed when the SGID verifies **and** its model is a registered attachable.
   Otherwise it's kept, because it may be all there is to render.
4. Galleries are normalized to a bare `div`.

Saving runs no queries: verifying an SGID only needs the app key. Nothing is sanitized on save, so a change to the
allowlist applies to existing documents.

`Option<Content>` columns take a `Content`, not a string. Rust's orphan rule doesn't let the crate implement
`FillValue<Option<Content>>` for `&str`.

---

## 6. Editors

```rust
pub trait Editor: Send + Sync + 'static {
    /// The name `RICH_TEXT_EDITOR` selects it by. Also the prefix of the `{name}-content` class.
    fn name(&self) -> &str;

    /// The template of the editor's input.
    fn input_view(&self) -> &str;

    /// Turns what the editor submits into the canonical format.
    fn to_canonical(&self, fragment: Fragment) -> Fragment { fragment }

    /// Turns the canonical format into what the editor loads.
    fn to_editable(&self, fragment: Fragment) -> Fragment { fragment }
}
```

- `Lexxy` and `Trix` are implementations like any other. Applications register theirs with `.editor(..)`.
- `to_canonical` of **every** editor runs on save, so each must leave alone the markup it doesn't recognize.
- The configured editor only picks `to_editable`, the input, and the wrapper class.
- `to_editor_html` sanitizes ([§9](#9-sanitization)), resolves attachables, sets each attachment's `content` from its
  attachable's `editor_content` unless it has a `url`, and then calls `to_editable`. Lexxy's JSON-encodes `content` on attachments without a
  `url`. Trix's builds the `figure` with `data-trix-attachment` and `data-trix-attributes`.

---

## 7. Attachables

### 7.1 The trait

```rust
pub trait Attachable: Send + Sync + 'static {
    fn render(&self, options: &RenderOptions) -> laravel::Result<Html>;

    fn content_type(&self) -> Cow<'_, str> { "application/octet-stream".into() }
    fn plain_text(&self, caption: Option<&str>) -> String { caption.unwrap_or_default().into() }
    fn markdown(&self, caption: Option<&str>) -> String { caption.unwrap_or_default().into() }

    /// What the editor shows. Defaults to `render`.
    fn editor_content(&self) -> laravel::Result<Html> { .. }

    /// Loads what rendering needs into every attachable of this type at once.
    fn load(_items: &mut [Self]) -> impl Future<Output = laravel::Result<()>> + Send where Self: Sized { .. }
}
```

`render` is synchronous and `load` is asynchronous and batched, so the API doesn't lead to one query per attachment.
`RenderOptions` says whether the attachment is in a gallery.

The trait has a method for each attribute a model may add to its attachment (`previewable`, `filename`, `filesize`,
`width`, `height`), all with defaults. `to_rich_text_sgid()` is available on every attachable model.

### 7.2 Registering

- **Models:** `.attachable::<User>()` takes an `Attachable` that's a model. Models with different key types can be
  registered together, which a `#[morph]` enum wouldn't allow.
- **Others:** `.custom_attachable::<OpengraphEmbed>()` takes an `Attachable` that's built from the attachment's
  attributes. It replaces PHP's `withCustomAttachables`.

```rust
pub trait FromAttachment: Attachable + Sized {
    fn from_attachment(attributes: &AttachmentAttributes) -> Option<Self>;
}
```

### 7.3 Resolving

The first match wins:

1. A custom attachable, in registration order
2. An SGID that verifies: the model it points to. If the model is gone, or isn't registered and there's no `content` to
   fall back on, `MissingAttachable`. An unregistered model is also logged as a warning.
3. `ContentAttachment`: a `content-type` containing `html`, and `content`
4. `RemoteImage`: a `url`, and a `content-type` starting with `image`
5. `RemoteFile`: a `url`, and a `content-type` in `file_content_types`
6. `MissingAttachable`

A deleted model's attachment is missing even if an older document still has its `content`. SGIDs that don't verify, such
as after rotating keys, carry on to step 3.

SGIDs are grouped by model and each group is located with one query through GlobalID's `Locate::locate_many`, which
returns an `Option` per SGID, in order. (`SignedGlobalId::locate_many` drops missing records, so positions are lost.)

---

## 8. Rendering

```rust
pub async fn show(post: Post) -> laravel::Result<View> {
    let body = post.summary.render().await?;

    Ok(view("posts.show", data! { post }).with_html("body", body))
}
```

1. Sanitize the document, with its attachment tags ([§9](#9-sanitization)).
2. Resolve the attachables ([§7.3](#73-resolving)), from attributes that are clean by now.
3. Replace galleries, then the remaining attachments, with their attachables' HTML.
4. Wrap it in `<div class="{editor}-content">`.

Each built-in attachable and the gallery has a view in the `rich-text` namespace, which applications override in
`resources/views/vendor/rich-text/`. The markup and class names are the PHP package's, so existing CSS works.

---

## 9. Sanitization

`render` and `to_editor_html` sanitize with `ammonia`. The editor needs it too: Lexxy inserts an attachment's `content`
into the page as HTML.

- **The order matters.** The user's HTML is cleaned before attachables' HTML is inserted. Attachables' views are the
  application's own code, so they're trusted and don't need to be allowlisted.
- **Allowlist:** ammonia's defaults, the attachment tag with the attributes in [§3](#3-the-canonical-format), and what
  the editors produce (such as `class`, and `data-language` on `pre`).
- **`content` attributes** are HTML that ammonia sees as plain text, so each is decoded and cleaned separately.
- **`url` and `href` on attachments** aren't URL attributes to ammonia. Ones with a scheme it wouldn't allow in a link,
  such as `javascript:`, are removed.

`.sanitize_using(|builder| ..)` adjusts the `ammonia::Builder`, which the crate re-exports. `content.render_unsanitized()`
skips it.

Plain text and Markdown aren't sanitized. They aren't HTML, and templates escape them.

---

## 10. Plain text and Markdown

Both resolve the attachables, replace each with its `plain_text` or `markdown`, and convert the document. They're ports
of `PlainTextConversion` and `MarkdownConversion`, and the PHP test suites for both are the specification, including
Markdown's escaping of link text and URLs.

Both sanitize first ([§9](#9-sanitization)), so they contain what readers see. They differ from PHP where PHP has bugs:

- Plain text decodes entities (`&`, not `&amp;`), numbers ordered lists by their items, and quotes quotes of many
  paragraphs.
- Markdown doesn't skip a number after a nested list, or turn blank bold text into `****`.
- Elements nested deeper than 128 levels lose their formatting, because a stack overflow aborts the process.

---

## 11. Models

### 11.1 The `rich_texts` table

```rust
#[has_rich_text]
#[model]
pub struct Post {
    pub id: i64,
    pub title: String,

    #[rich_text]
    pub body: HasOne<Option<RichText>>,
    #[rich_text]
    pub notes: HasOne<Option<EncryptedRichText>>,
}
```

The framework's `#[morph]` enums are closed, so a crate can't declare a `morph_to` to models it doesn't know. Instead,
`RichText::record_type` is a string, and `#[rich_text]` expands to a filtered relationship:

```rust
#[has_one(
    foreign_key = "record_id",
    filter = RichText::record_type.eq(Post::META.morph) & RichText::field.eq("body"),
)]
```

The framework fills in the columns a filter compares with `eq`, so relationships are plain framework code:

```rust
let post = create!(Post { title, body: RichText { body: html } }).await?;
let posts = Post::query().with(Post::body).get().await?;
```

For each `#[rich_text]` field, the macro also generates:

```rust
post.update_body(&html).await?;   // creates or updates the row, touches posts.updated_at if there is one, and loads post.body
```

Deleting a model leaves its `rich_texts` rows, as in PHP.

### 11.2 A column of the model's own

PHP's `'attribute' => true` needs no macro:

```rust
#[serde(skip)]
pub summary: Content,
```

### 11.3 Bringing your own model

The crate's `RichText` has `record_id: i64`. An application whose models have UUID or ULID keys, or that wants more
columns, declares its own model and names it in the field:

```rust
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
```

`#[rich_text]` works with any model that has those columns. A key type that doesn't match the parent's fails to compile.
Such an application also calls `.without_migrations()`.

### 11.4 Migration

The columns, types and unique index are the PHP migration's. Package migrations run automatically, so it does nothing
when `rich_texts` exists, which is the case on a PHP app's database.

`body` is nullable in the table and not in the crate's model. The PHP package always writes a string. An application
with `NULL` bodies brings its own model with an `Option<Content>`.

---

## 12. Encryption

```rust
pub trait Cipher: Send + Sync + 'static {
    fn encrypt(&self, html: &str) -> laravel::Result<String>;
    fn decrypt(&self, payload: &str) -> laravel::Result<String>;
}
```

- The default uses `laravel::crypt::encrypt_string`, which reads what PHP's `Crypt::encryptString` writes and tries
  `APP_PREVIOUS_KEYS`. `.encrypt_using(..)` replaces it for the whole application.
- It's app-wide because `#[model]` doesn't accept generics, which rules out `EncryptedRichText<MyCipher>`. Unlike PHP's
  callbacks, it isn't given the model and the field.
- `EncryptedContent` is the column type, a `Newtype` over the ciphertext. It accepts the same strings as `Content`, and
  canonicalizes before encrypting. `decrypt()?` returns the `Content`. Its `Debug` is redacted.
- `EncryptedRichText` is `RichText` with an `EncryptedContent` body, on the same table.

---

## 13. Frontend

### 13.1 Input

A MiniJinja macro that renders the configured editor's `input_view`:

```html
{% from "rich-text::components" import rich_text_input %}

{{ rich_text_input(id="post_body", name="body", value=body_html) }}
```

The value is `to_editor_html().await?`, passed by the handler. Inertia applications pass the same strings as props.

`attrs` adds attributes to the editor's element, and a `call` block puts elements inside of Lexxy's, such as prompts.

### 13.2 Styles

```html
{{ rich_text_styles(theme="daisyui") }}
```

The attachment and daisyUI styles for each editor are embedded in the crate and linked with `vendor_asset`, so upgrading
the crate updates them. The editors' own CSS comes from their npm packages.

### 13.3 `rich-text:install`

- Adds the npm package of the chosen editor (`@37signals/lexxy` or `trix`)
- Writes `resources/js/libs/{editor}.js`, which imports the editor and its CSS, and for Lexxy sets `attachmentTagName` to
  the configured tag
- Imports that file from the app's entry point
- Sets `RICH_TEXT_EDITOR` in `.env` and `.env.example` when the editor isn't the configured one

The script is JavaScript in TypeScript applications too, because neither editor ships types.

It's safe to run twice, doesn't replace files without `--force`, and is only registered in the `local` and `testing`
environments. It follows `stimulus:install`.

### 13.4 `rich-text:skills`

Publishes [Agent Skills](https://agentskills.io) to the application's `.agents/skills/`, as `turbo:skills` does.

- `app-skills/` holds two: `rich-text-basics` and `rich-text-attachables`. Each is a `SKILL.md` with the rules and
  pitfalls that agents need.
- For the rest, they point to `docs/` in the installed crate, so there's one copy, and it matches the crate's version.
  `docs-path.mjs` prints where it is. It's a Node script, as in Laravel's skeleton.
- The package owns the files, which have a "Managed by rich-text-laravel" comment. Every run rewrites them, and removes
  the `rich-text-*` skills with that comment that aren't shipped anymore.
- `app-skills/guideline.md` goes between `<!-- rich-text-laravel -->` and `<!-- /rich-text-laravel -->` in `AGENTS.md`.
  Without an `AGENTS.md`, the command warns.
- It's only registered in the `local` and `testing` environments. `rich-text:install` runs it, unless
  `--without-skills`.

---

## 14. Testing

- Integration tests in `tests/`, one file per area, on SQLite.
- The PHP tests that cover kept features are ported.
- **Fixtures:** documents, SGIDs and encrypted bodies generated by the PHP package with a fixed `APP_KEY`, from both
  editors. The script that generates them is committed next to them.
- **Sanitization:** scripts, event handlers and `javascript:` URLs, each in the document, in both formats of `content`,
  and in attachment URLs.
- **Queries:** rendering several attachments of one model makes one query.
- **Models:** an application's own UUID `RichText`, and the migration on a database that has `rich_texts`.

---

## 15. Delivery plan

A stack of pull requests managed with `gh stack`, rooted on `0.x`. Each passes `cargo fmt --all --check`,
`cargo clippy --workspace --all-targets -- -D warnings` and `cargo test --workspace` on its own.

| # | Branch | Delivers | Sections |
| --- | --- | --- | --- |
| 1 | `spec` | Library scaffold, CI, license, this document | 1, 2.1 |
| 2 | `content` | Provider, config, `Fragment`, `Content`, the canonical format, links | 2–4 |
| 3 | `editors` | `Editor`, Trix, Lexxy, saving | 5, 6 |
| 4 | `attachables` | `Attachable`, registration, resolving, galleries, minification | 5, 7 |
| 5 | `rendering` | `render`, views, sanitization, `to_editor_html` | 6, 8, 9 |
| 6 | `conversions` | Plain text and Markdown | 10 |
| 7 | `models` | `RichText`, `#[has_rich_text]`, the migration, encryption | 11, 12 |
| 8 | `frontend` | Input, styles, `rich-text:install` | 13 |
| 9 | `docs` | README and `docs/`, including uploads and mentions | — |

When a later pull request shows that an earlier decision was wrong, the fix goes into the pull request that owns the
code, and this document is updated in the same commit.

---

## 16. Later

- A demo application
- React components for Inertia
- Deleting `rich_texts` rows with their model
- Re-signing stored SGIDs after a key rotation
- Agent skills, as in `stimulus:skills`
