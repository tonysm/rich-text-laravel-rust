# Editors

- [The input](#the-input)
- [Styles](#styles)
- [Configuration](#configuration)
- [Your own editor](#your-own-editor)

## The input

`rich_text_input` renders the editor that's configured:

```html
{% from "rich-text::components" import rich_text_input %}

{{ rich_text_input(id="post_body", name="body", value=old("body", body), attrs={"placeholder": "Write something…"}) }}
```

| Argument | |
| --- | --- |
| `id` | The editor's ID |
| `name` | The form field's name |
| `value` | The document, from `to_editor_html` |
| `attrs` | More attributes for the editor's element |

A `{% call %}` block adds elements inside of Lexxy's, such as [prompts](attachments.md#mentions).

To edit a document, pass the HTML for its editor to the view:

```rust,ignore
use laravel::view::{View, data, view};

async fn edit(content: Content) -> laravel::Result<View> {
    let body = content.to_editor_html().await?;

    Ok(view("posts.edit", data! { body }))
}
```

With Inertia, pass the same HTML as a prop, and render the editor's element in your component.

## Styles

Add the editor's styles to your layout's head, with a theme if you use [daisyUI](https://daisyui.com):

```html
{% from "rich-text::components" import rich_text_styles %}

{{ rich_text_styles(theme="daisyui") }}
```

The editors' own styles come from their npm packages, which `rich-text:install` imports.

## Configuration

| Variable | Default | |
| --- | --- | --- |
| `RICH_TEXT_EDITOR` | `lexxy` | The editor that's used |
| `RICH_TEXT_ATTACHMENT_TAG` | `rich-text-attachment` | The tag of attachments in documents |

A document can be saved from either editor, whichever is configured.

Changing the tag doesn't change the documents that are stored. With Lexxy, also change it in `resources/js/libs/lexxy.js`.

### `rich-text:install`

| Option | |
| --- | --- |
| `--editor=lexxy`, `--editor=trix` | The editor to install, instead of the one that's configured |
| `--force` | Replace `resources/js/libs/{lexxy,trix}.js` if it exists |
| `--no-install` | Don't install the npm package |
| `--without-skills` | Don't publish the [agent skills](../README.md#agent-skills) |

The command is only available in the `local` and `testing` environments.

## Your own editor

Implement `Editor`, register it, and set `RICH_TEXT_EDITOR` to its name. It converts between what the editor works with
and the tags that are stored:

```rust,no_run
use rich_text::{AttachmentAttributes, Editor, Fragment, Replace, RichTextServiceProvider, attachment_tag};

struct Tiptap;

impl Editor for Tiptap {
    fn name(&self) -> &str {
        "tiptap"
    }

    fn input_view(&self) -> &str {
        "inputs.tiptap"
    }

    fn to_canonical(&self, fragment: Fragment) -> Fragment {
        let tag = attachment_tag();

        fragment.replace("tiptap-mention", |mention| {
            Replace::Html(AttachmentAttributes::of(mention).to_html(&tag))
        })
    }

    fn to_editable(&self, fragment: Fragment) -> Fragment {
        fragment.replace(&attachment_tag(), |attachment| {
            Replace::Html(AttachmentAttributes::of(attachment).to_html("tiptap-mention"))
        })
    }
}

let provider = RichTextServiceProvider::new().editor(Tiptap);
```

The input's view receives `id`, `name`, `value`, `attrs` and `slot`.
