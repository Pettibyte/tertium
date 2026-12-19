//! Translate named Rust fields into typed catalog entries. The controls crate owns the schema.

use proc_macro::TokenStream;
use quote::quote;
use syn::{Data, DeriveInput, Error, Fields, LitStr, parse_macro_input};

/// Declare a component with optional `#[control(web = "...", ios = "...", macos = "...", windows = "...")]` source paths.
#[proc_macro_derive(Control, attributes(control))]
pub fn control(input: TokenStream) -> TokenStream {
    // Report malformed declarations at the field or attribute that caused the error.
    expand(parse_macro_input!(input as DeriveInput))
        .unwrap_or_else(|error| error.into_compile_error().into())
}

fn expand(input: DeriveInput) -> syn::Result<TokenStream> {
    let name = input.ident;
    let Data::Struct(data) = input.data else {
        return Err(Error::new_spanned(name, "Control requires a struct"));
    };
    let Fields::Named(fields) = data.fields else {
        return Err(Error::new_spanned(name, "Control requires named fields"));
    };
    let mut paths = Vec::new();
    for attr in input
        .attrs
        .iter()
        .filter(|attr| attr.path().is_ident("control"))
    {
        attr.parse_nested_meta(|meta| {
            let target = if meta.path.is_ident("web") {
                "web"
            } else if meta.path.is_ident("ios") {
                "ios"
            } else if meta.path.is_ident("macos") {
                "macos"
            } else if meta.path.is_ident("windows") {
                "windows"
            } else {
                return Err(meta.error("expected web, ios, macos, or windows"));
            };
            if paths.iter().any(|(key, _)| *key == target) {
                return Err(meta.error("duplicate renderer target"));
            }
            paths.push((target, meta.value()?.parse::<LitStr>()?));
            Ok(())
        })?;
    }
    let implementations = paths
        .iter()
        .map(|(target, path)| quote! { (#target, #path) });
    // Resolve the marker trait on the actual Rust type, including aliases.
    let mut properties = Vec::new();
    for field in fields.named {
        let key = field.ident.unwrap();
        if key == "component" {
            return Err(Error::new_spanned(
                key,
                "component is the reserved A2UI discriminator",
            ));
        }
        let ty = field.ty;
        properties
            .push(quote! { (stringify!(#key), <#ty as ::tertium_controls::Property>::describe()) });
    }
    Ok(quote! {
        impl ::tertium_controls::Control for #name {
            fn definition() -> ::tertium_controls::Definition {
                ::tertium_controls::Definition {
                    name: stringify!(#name),
                    implementations: &[#(#implementations),*],
                    properties: vec![#(#properties),*],
                }
            }
        }
    }
    .into())
}
