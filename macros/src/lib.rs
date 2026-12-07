//! The procedural macros of `rich-text-laravel`. Use them through the `rich_text` crate, which
//! re-exports and documents them.

use proc_macro::TokenStream;
use proc_macro2::TokenStream as TokenStream2;
use quote::{format_ident, quote};
use syn::ext::IdentExt;
use syn::{Field, Fields, GenericArgument, ItemStruct, PathArguments, Type, parse_macro_input, parse_quote};

/// Stores `#[rich_text]` fields of a model in the `rich_texts` table.
#[proc_macro_attribute]
pub fn has_rich_text(args: TokenStream, item: TokenStream) -> TokenStream {
    let mut item = parse_macro_input!(item as ItemStruct);

    match expand(&args.into(), &mut item) {
        Ok(methods) => quote!(#item #methods).into(),
        Err(error) => error.to_compile_error().into(),
    }
}

fn expand(args: &TokenStream2, item: &mut ItemStruct) -> syn::Result<TokenStream2> {
    if !args.is_empty() {
        return Err(syn::Error::new_spanned(args, "`#[has_rich_text]` takes no arguments"));
    }

    let is_model = |attribute: &syn::Attribute| {
        let segment = attribute.path().segments.last();

        segment.is_some_and(|segment| segment.ident == "model")
    };

    if !item.attrs.iter().any(is_model) {
        return Err(syn::Error::new_spanned(
            &item.ident,
            "`#[has_rich_text]` goes on a model, above its `#[model]` attribute",
        ));
    }

    let model = &item.ident;
    let Fields::Named(fields) = &mut item.fields else {
        return Err(syn::Error::new_spanned(model, "`#[has_rich_text]` needs named fields"));
    };

    let touches = fields
        .named
        .iter()
        .any(|field| field.ident.as_ref().is_some_and(|name| name == "updated_at"));
    let mut methods = Vec::new();

    for field in &mut fields.named {
        let Some(position) = field
            .attrs
            .iter()
            .position(|attribute| attribute.path().is_ident("rich_text"))
        else {
            continue;
        };

        field.attrs.remove(position).meta.require_path_only()?;

        let related = related(field)?;
        let name = field.ident.clone().expect("the fields are named");
        let column = name.unraw().to_string();

        field.attrs.push(parse_quote! {
            #[has_one(
                foreign_key = "record_id",
                filter = #related::record_type.eq(<#model as ::laravel::model::Model>::META.morph)
                    & #related::field.eq(#column)
            )]
        });

        methods.push(update_method(field, &related, &column, touches));
    }

    if methods.is_empty() {
        return Err(syn::Error::new_spanned(
            model,
            "`#[has_rich_text]` needs at least one `#[rich_text]` field",
        ));
    }

    Ok(quote! {
        impl #model {
            #(#methods)*
        }
    })
}

fn update_method(field: &Field, related: &Type, column: &str, touches: bool) -> TokenStream2 {
    let (name, visibility) = (&field.ident, &field.vis);
    let method = format_ident!("update_{column}");
    let docs = format!("Saves the HTML that an editor submits as the model's `{column}`, and loads it.");
    let touch = touches.then(|| quote!(self.update().updated_at(::laravel::now()).await?;));

    quote! {
        #[doc = #docs]
        #visibility async fn #method(&mut self, html: &str) -> ::laravel::Result<()> {
            let key = <Self as ::laravel::model::Model>::META.key.get(&*self).clone();

            ::laravel::db::transaction(async |_| {
                #related::update_or_create(
                    #related::record_type.eq(<Self as ::laravel::model::Model>::META.morph)
                        & #related::record_id.eq(key.clone())
                        & #related::field.eq(#column),
                    ::laravel::model::create!(#related { body: html, .. }),
                )
                .await?;
                #touch

                Ok(())
            })
            .await?;

            self.load(Self::#name).await
        }
    }
}

/// Returns the `T` of a `HasOne<Option<T>>`.
fn related(field: &Field) -> syn::Result<Type> {
    let related = argument(&field.ty, "HasOne").and_then(|optional| argument(optional, "Option"));

    related.cloned().ok_or_else(|| {
        syn::Error::new_spanned(&field.ty, "A `#[rich_text]` field's type is `HasOne<Option<RichText>>`")
    })
}

fn argument<'a>(ty: &'a Type, name: &str) -> Option<&'a Type> {
    let Type::Path(path) = ty else { return None };
    let segment = path.path.segments.last().filter(|segment| segment.ident == name)?;
    let PathArguments::AngleBracketed(arguments) = &segment.arguments else {
        return None;
    };

    match arguments.args.first()? {
        GenericArgument::Type(ty) => Some(ty),
        _ => None,
    }
}
