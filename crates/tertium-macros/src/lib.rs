//! Generate a compiler contract and typed session registration from the same
//! Rust declarations. The macros do not read screen files or run app code.

use proc_macro::TokenStream;
use proc_macro2::{Span, TokenStream as Tokens};
use quote::quote;
use syn::{
    Data, DeriveInput, Error, Expr, Fields, FnArg, Ident, ImplItem, ImplItemFn, ItemImpl, LitStr,
    Pat, Result, Token, Type, ext::IdentExt, parse::Parse, parse::ParseStream, parse_macro_input,
};

/// Describe a struct with named fields without constructing a model instance.
#[proc_macro_derive(PageModel)]
pub fn derive_page_model(input: TokenStream) -> TokenStream {
    let input = parse_macro_input!(input as DeriveInput);
    expand_model(input)
        .unwrap_or_else(Error::into_compile_error)
        .into()
}

fn expand_model(input: DeriveInput) -> Result<Tokens> {
    let Data::Struct(data) = input.data else {
        return Err(Error::new_spanned(
            input.ident,
            "PageModel needs a struct with named fields",
        ));
    };
    let Fields::Named(fields) = data.fields else {
        return Err(Error::new_spanned(
            input.ident,
            "PageModel needs a struct with named fields",
        ));
    };
    // Descriptors, seeds and updates must agree on names and field boundaries.
    for attr in input
        .attrs
        .iter()
        .chain(fields.named.iter().flat_map(|f| &f.attrs))
    {
        if attr.path().is_ident("serde") {
            let items = attr.parse_args_with(
                syn::punctuated::Punctuated::<syn::Meta, Token![,]>::parse_terminated,
            )?;
            for item in items {
                if !["crate", "deny_unknown_fields", "default"]
                    .iter()
                    .any(|key| item.path().is_ident(key))
                {
                    return Err(Error::new_spanned(
                        item,
                        "PageModel supports only serde(crate), serde(default) and serde(deny_unknown_fields)",
                    ));
                }
            }
        }
    }
    let name = input.ident;
    let mut generics = input.generics;
    // Ask each field type for its descriptor so nested models use the same contract.
    let descriptors = fields.named.iter().map(|field| {
        let key = wire_name(field.ident.as_ref().expect("named field"));
        let ty = &field.ty;
        quote!(#key: <#ty as ::tertium::PageModel>::descriptor())
    });
    // Only generic input needs generated bounds. Concrete types get a direct
    // diagnostic at the descriptor call when they lack a PageModel impl.
    if !generics.params.is_empty() {
        for field in &fields.named {
            let ty = &field.ty;
            generics
                .make_where_clause()
                .predicates
                .push(syn::parse_quote!(#ty: ::tertium::PageModel));
        }
    }
    // Compare in declaration order. Never serialize an unchanged collection.
    let changes = fields.named.iter().map(|field| {
        let id = field.ident.as_ref().expect("named field");
        let key = wire_name(id);
        quote! {
            if self.#id != before.#id {
                changes.push((concat!("/", #key).into(), ::tertium::__private::serde_json::to_value(&self.#id)?));
            }
        }
    });
    let mut change_bounds = generics.clone();
    if !generics.params.is_empty() {
        for field in &fields.named {
            let ty = &field.ty;
            change_bounds
                .make_where_clause()
                .predicates
                .push(syn::parse_quote!(#ty: ::core::cmp::PartialEq + ::tertium::serde::Serialize));
        }
    }
    let (change_generics, _, change_where) = change_bounds.split_for_impl();
    let (impl_generics, ty_generics, where_clause) = generics.split_for_impl();
    Ok(quote! {
        impl #impl_generics ::tertium::PageModel for #name #ty_generics #where_clause {
            fn descriptor() -> ::tertium::Value {
                ::tertium::json!({ #(#descriptors),* })
            }

        }
        impl #change_generics ::tertium::__private::Changes for #name #ty_generics #change_where {
            fn changes(&self, before: &Self) -> ::tertium::__private::serde_json::Result<::std::vec::Vec<(::std::string::String, ::tertium::Value)>> {
                let mut changes = ::std::vec::Vec::new();
                #(#changes)*
                Ok(changes)
            }
        }
    })
}

/// Declare a page's access policy, visible model, optional local state, hooks and actions.
/// Apply this to an inherent impl in the page's own module.
#[proc_macro_attribute]
pub fn page(args: TokenStream, input: TokenStream) -> TokenStream {
    let args = parse_macro_input!(args as PageArgs);
    let input = parse_macro_input!(input as ItemImpl);
    expand_page(args, input)
        .unwrap_or_else(Error::into_compile_error)
        .into()
}

struct PageArgs {
    access: Expr,
    model: Type,
    local: Type,
    route: Option<Type>,
    sign_in: bool,
}

impl Parse for PageArgs {
    fn parse(input: ParseStream<'_>) -> Result<Self> {
        let (mut access, mut model, mut route, mut sign_in) = (None, None, None, None);
        let mut local = None;
        while !input.is_empty() {
            let key: Ident = input.parse()?;
            input.parse::<Token![=]>()?;
            match key.to_string().as_str() {
                "access" if access.is_none() => access = Some(input.parse()?),
                "model" if model.is_none() => model = Some(input.parse()?),
                "local" if local.is_none() => local = Some(input.parse()?),
                "route" if route.is_none() => route = Some(input.parse()?),
                "sign_in" if sign_in.is_none() => {
                    sign_in = Some(input.parse::<syn::LitBool>()?.value)
                }
                "access" | "model" | "local" | "route" | "sign_in" => {
                    return Err(Error::new(key.span(), "duplicate page argument"));
                }
                _ => {
                    return Err(Error::new(
                        key.span(),
                        "expected `access`, `model`, `local`, `route`, or `sign_in`",
                    ));
                }
            }
            if !input.is_empty() {
                input.parse::<Token![,]>()?;
            }
        }
        // Context aliases are opaque. The declaration supplies the concrete types.
        Ok(Self {
            access: access
                .ok_or_else(|| Error::new(Span::call_site(), "page requires `access = ...`"))?,
            model: model
                .ok_or_else(|| Error::new(Span::call_site(), "page requires `model = ...`"))?,
            local: local.unwrap_or_else(|| syn::parse_quote!(())),
            route,
            sign_in: sign_in.unwrap_or(false),
        })
    }
}

fn wire_name(name: &Ident) -> LitStr {
    LitStr::new(&name.unraw().to_string(), name.span())
}

struct Parameter<'a> {
    ident: &'a Ident,
    ty: &'a Type,
}

// Generated wrappers call associated functions and decode arguments by name.
// A receiver or a destructuring pattern does not fit this contract.
fn action_params(method: &ImplItemFn) -> Result<Vec<Parameter<'_>>> {
    let sig = &method.sig;
    if sig.unsafety.is_some() || sig.abi.is_some() || sig.variadic.is_some() {
        return Err(Error::new_spanned(
            sig,
            "page handlers must be safe Rust functions",
        ));
    }
    if !sig.generics.params.is_empty() {
        return Err(Error::new_spanned(
            sig,
            "page actions cannot declare generic parameters",
        ));
    }
    sig.inputs
        .iter()
        .map(|arg| {
            let FnArg::Typed(arg) = arg else {
                return Err(Error::new_spanned(
                    arg,
                    "page actions cannot take a `self` receiver",
                ));
            };
            if !arg.attrs.is_empty() {
                return Err(Error::new_spanned(
                    arg,
                    "page action parameters cannot have attributes",
                ));
            }
            match arg.pat.as_ref() {
                Pat::Ident(pat) if pat.by_ref.is_none() && pat.subpat.is_none() => Ok(Parameter {
                    ident: &pat.ident,
                    ty: &arg.ty,
                }),
                _ => Err(Error::new_spanned(
                    &arg.pat,
                    "page actions need a name for each parameter",
                )),
            }
        })
        .collect()
}

fn expand_page(args: PageArgs, input: ItemImpl) -> Result<Tokens> {
    if input.trait_.is_some() || !input.generics.params.is_empty() {
        return Err(Error::new_spanned(
            &input.self_ty,
            "page requires a non-generic inherent impl",
        ));
    }
    let PageArgs {
        access,
        model,
        route,
        sign_in,
        local,
    } = args;
    let self_ty = &input.self_ty;
    // One pass keeps the compiler metadata and runtime wrappers in sync.
    // Load hooks go into startup code, not the list of screen actions.
    let mut actions = Vec::new();
    let mut handlers = Vec::new();
    let mut load_hooks = Vec::new();
    let mut access_hook = None;
    for item in &input.items {
        let ImplItem::Fn(method) = item else { continue };
        let params = action_params(method)?;
        let method_name = &method.sig.ident;
        let action = wire_name(method_name);
        // Copy the method's cfg gates to each generated use. A gated method must not
        // leave metadata or a wrapper behind in a build that omits it.
        let cfg: Vec<_> = method
            .attrs
            .iter()
            .filter(|attr| attr.path().is_ident("cfg"))
            .collect();
        if let Some(attr) = method
            .attrs
            .iter()
            .find(|attr| attr.path().is_ident("cfg_attr"))
        {
            return Err(Error::new_spanned(
                attr,
                "page actions support `cfg`, not `cfg_attr`",
            ));
        }
        let is_async = method.sig.asyncness.is_some();
        if method_name.unraw() == "access" {
            if is_async
                || !cfg.is_empty()
                || access_hook.is_some()
                || params.len() != 1 + usize::from(route.is_some())
            {
                return Err(Error::new_spanned(
                    &method.sig,
                    "access must be synchronous and take &crate::App followed by the declared route, if any",
                ));
            }
            let arg = route.as_ref().map(|ty| quote!(, <#ty as ::core::convert::TryFrom<&::tertium::Route>>::try_from(_route)?));
            access_hook = Some(quote!(_app.read(|app| Ok(<#self_ty>::#method_name(app #arg)))));
            continue;
        }
        // Only payload arguments belong to the renderer. Rust resolves context aliases.
        let Some((ctx, params)) = params.split_first() else {
            return Err(Error::new_spanned(
                &method.sig,
                "expected an owned ActionContext first",
            ));
        };
        if matches!(ctx.ty, Type::Reference(_) | Type::ImplTrait(_)) {
            return Err(Error::new_spanned(
                &method.sig,
                "expected an owned ActionContext first",
            ));
        }
        // Both kinds of handlers enter through the same task queue. A synchronous
        // handler finishes on its first poll and cannot run during payload decoding.
        let wait = is_async.then(|| quote!(.await));
        let ctx_ty = ctx.ty;
        let is_load = method_name.unraw() == "load";
        if is_load || method_name.unraw() == "foreground" {
            if !(params.is_empty() || is_load && params.len() == 1 && route.is_some()) {
                return Err(Error::new_spanned(
                    &method.sig,
                    "only load can take a declared route after the context",
                ));
            }
            let register = if is_load {
                quote!(register_load)
            } else {
                quote!(register_foreground)
            };
            let (capture, copy, arg) = if params.is_empty() {
                (None, None, None)
            } else {
                let ty = route
                    .as_ref()
                    .expect("typed load requires a route declaration");
                (
                    Some(quote! {
                        let args = <#ty as ::core::convert::TryFrom<&::tertium::Route>>::try_from(
                            _route
                        )?;
                    }),
                    Some(quote!(let args = args.clone();)),
                    Some(quote!(, args)),
                )
            };
            load_hooks.push(quote! {
                #(#cfg)*
                {
                    #capture
                    let factory = _factory.clone();
                    _session.#register(move |page| {
                        let ctx: #ctx_ty = factory.context(page);
                        #copy
                        ::std::boxed::Box::pin(async move { <#self_ty>::#method_name(ctx #arg) #wait })
                    })?;
                }
            });
            continue;
        }
        let descriptors = params.iter().map(|Parameter { ident, ty }| {
            let name = wire_name(ident);
            quote!(#name: <#ty as ::tertium::PageModel>::descriptor())
        });
        actions.push(quote! {
            #(#cfg)*
            actions.insert(#action.into(), ::tertium::json!({ #(#descriptors),* }));
        });
        let fields = params
            .iter()
            .map(|Parameter { ident, ty }| quote!(#ident: #ty));
        let call_args = params
            .iter()
            .map(|Parameter { ident, .. }| quote!(_payload.#ident));
        // Keep descriptors, named fields, and call order tied to one parameter list.
        handlers.push(quote! {
            #(#cfg)*
            #action => {
                #[derive(::tertium::serde::Deserialize)]
                #[serde(crate = "::tertium::serde", deny_unknown_fields)]
                struct __TertiumPayload { #(#fields),* }
                let factory = _factory.clone();
                _session.register_async::<::tertium::__private::NamedPayload<__TertiumPayload>>(
                    _action, _source,
                    move |page, ::tertium::__private::NamedPayload(_payload)| {
                        let ctx: #ctx_ty = factory.context(page);
                        ::std::boxed::Box::pin(async move { <#self_ty>::#method_name(ctx, #(#call_args),*) #wait })
                    },
                )?;
            }
        });
    }
    let has_access_hook = access_hook.is_some();
    let access_hook = access_hook.unwrap_or_else(|| quote!(Ok(::tertium::AccessDecision::Allow)));
    Ok(quote! {
        #input

        pub(crate) const __TERTIUM_SIGN_IN: bool = #sign_in;
        pub(crate) const __TERTIUM_ACCESS: ::tertium::PageAccess = #access;
        const _: () = {
            match __TERTIUM_ACCESS {
                ::tertium::PageAccess::Authenticated => {
                    assert!(!__TERTIUM_SIGN_IN, "a sign-in page must be public");
                    assert!(#has_access_hook, "an authenticated page needs an access hook");
                }
                ::tertium::PageAccess::Public => {
                    assert!(!#has_access_hook, "a public page cannot declare an access hook");
                }
            }
        };

        /// Check this destination without creating its page model.
        pub(crate) fn __tertium_access(_route: &::tertium::Route, _app: &::tertium::__private::AppState<crate::App>)
            -> ::core::result::Result<::tertium::AccessDecision, ::tertium::SessionError>
        {
            #access_hook
        }

        /// Return the page contract for the Tertium compiler.
        pub(crate) fn __tertium_contract() -> ::tertium::Value {
            let access = match __TERTIUM_ACCESS {
                ::tertium::PageAccess::Public => "public",
                ::tertium::PageAccess::Authenticated => "authenticated",
            };
            let model = <#model as ::tertium::PageModel>::descriptor();
            #[allow(unused_mut)]
            let mut actions = ::tertium::Map::new();
            #(#actions)*
            ::tertium::json!({
                "access": access, "signIn": __TERTIUM_SIGN_IN, "accessHook": #has_access_hook,
                "model": model, "actions": ::tertium::Value::Object(actions)
            })
        }

        /// Configure the page seed, load hook, and checked action sources for a destination.
        pub(crate) fn __tertium_configure_route(
            _session: &mut ::tertium::TertiumAppSession,
            _sources: &[(&'static str, &'static str)],
            _route: &::tertium::Route,
            _app: &::tertium::__private::AppState<crate::App>,
        ) -> ::core::result::Result<(), ::tertium::SessionError> {
            let _factory = ::tertium::__private::PageFactory::<#model, crate::App, #local>::install(_session, _app)?;
            #(#load_hooks)*
            for &(_action, _source) in _sources {
                match _action {
                    #(#handlers)*
                    _ => return ::core::result::Result::Err(::tertium::SessionError::UnknownAction),
                }
            }
            ::core::result::Result::Ok(())
        }
    })
}
