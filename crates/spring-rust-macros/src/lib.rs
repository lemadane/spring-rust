//! Thin controller routing macros; no runtime scanning or global registration.
use proc_macro::TokenStream;
use quote::quote;
use std::collections::HashSet;
use syn::{
    FnArg, GenericArgument, ImplItem, ItemFn, ItemImpl, LitStr, PathArguments, Type,
    parse_macro_input, spanned::Spanned,
};

#[proc_macro_attribute]
pub fn main(args: TokenStream, input: TokenStream) -> TokenStream {
    if !args.is_empty() {
        return syn::Error::new(
            proc_macro2::Span::call_site(),
            "#[spring_rust::main] takes no arguments",
        )
        .to_compile_error()
        .into();
    }
    let mut function = parse_macro_input!(input as ItemFn);
    if function.sig.asyncness.is_none()
        || !function.sig.inputs.is_empty()
        || !function.sig.generics.params.is_empty()
        || function.sig.ident != "main"
        || function.sig.unsafety.is_some()
        || function.sig.abi.is_some()
    {
        return syn::Error::new(
            function.sig.span(),
            "#[spring_rust::main] requires async fn main() without parameters or generics",
        )
        .to_compile_error()
        .into();
    }
    function.sig.asyncness = None;
    let body = function.block;
    function.block = syn::parse_quote!({
        ::spring_rust::__private::tokio::runtime::Builder::new_multi_thread()
            .enable_all().build().expect("failed to construct Tokio runtime")
            .block_on(async move #body)
    });
    quote!(#function).into()
}
#[proc_macro_attribute]
pub fn rest_controller(args: TokenStream, input: TokenStream) -> TokenStream {
    let prefix = parse_macro_input!(args as LitStr);
    let implementation = parse_macro_input!(input as ItemImpl);
    expand(prefix, implementation)
        .unwrap_or_else(|error| error.to_compile_error())
        .into()
}
fn expand(prefix: LitStr, mut implementation: ItemImpl) -> syn::Result<proc_macro2::TokenStream> {
    validate_path(&prefix)?;
    if implementation.trait_.is_some()
        || !implementation.generics.params.is_empty()
        || implementation.generics.where_clause.is_some()
    {
        return Err(syn::Error::new(
            implementation.span(),
            "rest_controller requires a nongeneric inherent impl",
        ));
    }
    let mut routes = Vec::new();
    let mut requirements = Vec::new();
    let mut seen = HashSet::new();
    for item in &mut implementation.items {
        let ImplItem::Fn(method) = item else {
            continue;
        };
        let mut mapping = None;
        let mut attributes = Vec::new();
        for attribute in std::mem::take(&mut method.attrs) {
            let name = attribute
                .path()
                .segments
                .last()
                .map(|s| s.ident.to_string())
                .unwrap_or_default();
            if matches!(
                name.as_str(),
                "get" | "post" | "put" | "patch" | "delete" | "head" | "options"
            ) {
                if mapping.is_some() {
                    return Err(syn::Error::new(
                        attribute.span(),
                        "each handler must have exactly one HTTP method attribute",
                    ));
                }
                let path: LitStr = attribute.parse_args()?;
                validate_path(&path)?;
                mapping = Some((syn::Ident::new(&name, attribute.span()), path));
            } else {
                attributes.push(attribute);
            }
        }
        method.attrs = attributes;
        let Some((verb, path)) = mapping else {
            continue;
        };
        if method.sig.asyncness.is_none()
            || method.sig.receiver().is_some()
            || !method.sig.generics.params.is_empty()
            || method.sig.unsafety.is_some()
        {
            return Err(syn::Error::new(
                method.sig.span(),
                "route handlers must be async associated functions without self, unsafe or generics; use Inject<T> for services",
            ));
        }
        if method
            .attrs
            .iter()
            .any(|a| a.path().is_ident("cfg") || a.path().is_ident("cfg_attr"))
        {
            return Err(syn::Error::new(
                method.span(),
                "conditional route methods are unsupported; conditionally register the whole controller",
            ));
        }
        let full_path = format!("{}{}", prefix.value().trim_end_matches('/'), path.value());
        validate_path(&LitStr::new(&full_path, path.span()))?;
        if !seen.insert((verb.to_string(), full_path.clone())) {
            return Err(syn::Error::new(
                path.span(),
                "duplicate HTTP method and path in controller",
            ));
        }
        for argument in &method.sig.inputs {
            if let FnArg::Typed(argument) = argument
                && let Type::Path(path) = &*argument.ty
                && let Some(segment) = path.path.segments.last()
                && segment.ident == "Inject"
                && let PathArguments::AngleBracketed(arguments) = &segment.arguments
                && let Some(GenericArgument::Type(service)) = arguments.args.first()
            {
                requirements.push(quote!(context.require::<#service>()?;));
            }
        }
        let name = &method.sig.ident;
        routes.push(quote!(.route(#full_path, ::spring_rust::axum::routing::#verb(Self::#name))));
    }
    if routes.is_empty() {
        return Err(syn::Error::new(
            implementation.span(),
            "controller must declare at least one HTTP route",
        ));
    }
    let ty = &implementation.self_ty;
    Ok(quote! {
        #implementation
        impl ::spring_rust::Controller for #ty {
            fn validate(context: &::spring_rust::Context) -> ::spring_rust::Result {
                #(#requirements)*
                let _ = context;
                Ok(())
            }
            fn router() -> ::spring_rust::axum::Router<::spring_rust::Context> {
                ::spring_rust::axum::Router::new() #(#routes)*
            }
        }
    })
}
fn validate_path(path: &LitStr) -> syn::Result<()> {
    let value = path.value();
    if !value.starts_with('/') || value.contains('?') || value.contains('#') || value.contains("//")
    {
        return Err(syn::Error::new(
            path.span(),
            "route paths must begin with / and cannot contain query strings, fragments or empty segments",
        ));
    }
    for (index, segment) in value.split('/').enumerate() {
        if segment.starts_with(':') || segment.starts_with('*') {
            return Err(syn::Error::new(
                path.span(),
                "use Axum 0.8 path syntax: /{id} or /{*rest}",
            ));
        }
        if segment.contains('{') || segment.contains('}') {
            let name = segment
                .strip_prefix('{')
                .and_then(|s| s.strip_suffix('}'))
                .ok_or_else(|| {
                    syn::Error::new(
                        path.span(),
                        "path parameters must occupy a complete segment: {id}",
                    )
                })?;
            let identifier = name.strip_prefix('*').unwrap_or(name);
            if identifier.is_empty()
                || !identifier
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'_')
                || (name.starts_with('*') && index != value.split('/').count() - 1)
            {
                return Err(syn::Error::new(
                    path.span(),
                    "invalid path parameter; catch-all parameters must be last",
                ));
            }
        }
    }
    Ok(())
}
macro_rules! standalone_route {
    ($($name:ident),*) => { $(
        #[proc_macro_attribute]
        pub fn $name(_args: TokenStream, _input: TokenStream) -> TokenStream {
            syn::Error::new(proc_macro2::Span::call_site(), "HTTP route attributes must be inside a #[rest_controller(\"/prefix\")] impl").to_compile_error().into()
        }
    )* };
}
standalone_route!(get, post, put, patch, delete, head, options);

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn invalid_paths_are_rejected_before_router_construction() {
        for path in [
            "hello",
            "/:id",
            "/?a=b",
            "/#fragment",
            "/a//b",
            "/{id",
            "/{}",
            "/{*rest}/tail",
            "/{id-name}",
        ] {
            assert!(
                validate_path(&LitStr::new(path, proc_macro2::Span::call_site())).is_err(),
                "accepted {path}"
            );
        }
        for path in ["/", "/hello", "/{id}", "/{*rest}"] {
            validate_path(&LitStr::new(path, proc_macro2::Span::call_site())).unwrap();
        }
    }
    #[test]
    fn generic_empty_sync_and_ambiguous_controllers_are_rejected() {
        for implementation in [
            quote!(
                impl<T> Api<T> {
                    #[get("/x")]
                    async fn x() {}
                }
            ),
            quote!(impl Api { fn helper() {} }),
            quote!(impl Api { #[get("/x")] fn x() {} }),
            quote!(impl Api { #[get("/x")] #[post("/x")] async fn x() {} }),
            quote!(impl Api { #[get("/x")] #[cfg(test)] async fn x() {} }),
        ] {
            assert!(
                expand(
                    syn::parse_quote!("/api"),
                    syn::parse2(implementation).unwrap()
                )
                .is_err()
            );
        }
        let implementation = syn::parse_quote!(impl Api { #[get("/tail")] async fn x() {} });
        assert!(expand(syn::parse_quote!("/{*prefix}"), implementation).is_err());
    }
}
