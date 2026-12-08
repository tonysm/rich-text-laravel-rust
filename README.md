# Rich Text for Laravel Rust

Rich text for [Laravel Rust](https://laravel.com/rust), with the [Lexxy](https://github.com/basecamp/lexxy) and
[Trix](https://trix-editor.org) editors. It's the Rust port of
[Rich Text Laravel](https://github.com/tonysm/rich-text-laravel), and reads [what that package stored](docs/php.md).

- Store documents in your model's columns, or in a table of their own
- Attach models to documents, such as the users they mention
- Render documents, sanitized, as HTML, plain text or Markdown
- Encrypt documents

## Installation

```shell
cargo add rich-text-laravel
```

Register the service provider in `src/app.rs`:

```rust,no_run
use laravel::Application;
use rich_text::RichTextServiceProvider;

Application::configure()
    .with_providers(|providers| {
        providers.add(RichTextServiceProvider::new());
    });
```

Then install the editor, and run the migration that creates the `rich_texts` table:

```shell
laravel rich-text:install
laravel migrate
```

`rich-text:install` adds the editor's npm package, and imports it from your `resources/js/app.*` file. It installs Lexxy,
or Trix with `--editor=trix`.

## Usage

Add a rich text field to a model:

```rust,no_run
use laravel::model::{HasOne, model};
use rich_text::{RichText, has_rich_text};

#[has_rich_text]
#[model]
pub struct Post {
    pub id: i64,
    pub title: String,
    #[rich_text]
    pub body: HasOne<Option<RichText>>,
}
```

Add the editor to a form, and its styles to your layout:

```html
{% from "rich-text::components" import rich_text_input, rich_text_styles %}

<head>
    {{ rich_text_styles() }}
</head>

<form action="/posts" method="post">
    {{ csrf_field() }}
    <input name="title">
    {{ rich_text_input(id="post_body", name="body") }}
    <button>Save</button>
</form>
```

Save what the form submits, and render it:

```rust,ignore
use laravel::model::create;
use laravel::prelude::*;
use laravel::view::{Html, View, data, view};

#[laravel::input]
#[validate(anyone)]
pub struct NewPost {
    #[validate(required)]
    pub title: String,
    #[validate(required, max_length(50000))]
    pub body: String,
}

pub async fn store(Valid(input): Valid<NewPost>) -> laravel::Result<Redirect> {
    let post = create!(Post { title: input.title, body: RichText { body: input.body } }).await?;

    Ok(Redirect::to(format!("/posts/{}", post.id)))
}

pub async fn show(mut post: Post) -> laravel::Result<View> {
    post.load(Post::body).await?;

    let body = match &*post.body {
        Some(text) => text.body.render().await?,
        None => Html::raw(""),
    };

    Ok(view("posts.show", data! { post }).with_html("body", body))
}
```

```html
<h1>{{ post.title }}</h1>
{{ body }}
```

> [!WARNING]
> Limit the size of the documents you accept, as `max_length` does here. Parsing HTML that's nested very deeply is slow.

## Agent skills

`rich-text:install` also publishes two [Agent Skills](https://agentskills.io) to `.agents/skills/`: `rich-text-basics`, for
storing and rendering documents, and `rich-text-attachables`, for mentions, uploads and other attachments. It adds a
section to your `AGENTS.md` that tells agents when to use them.

After updating the package, update them too:

```shell
laravel rich-text:skills
```

The package manages these files, so add your own notes to a skill of yours. To not publish them, pass `--without-skills`
to `rich-text:install`.

## Documentation

- [Documents](docs/documents.md): storing, rendering, sanitizing, converting and encrypting them
- [Attachments](docs/attachments.md): mentions, uploads, galleries and other attachables
- [Editors](docs/editors.md): the input, the styles, configuration and your own editors
- [Testing](docs/testing.md)
- [Coming from PHP](docs/php.md)

## License

The MIT License (MIT). Please see [License File](LICENSE.md) for more information.
