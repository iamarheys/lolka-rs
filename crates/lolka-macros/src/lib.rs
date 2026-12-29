#![doc = include_str!("../README.md")]
#![forbid(unsafe_code)]
use proc_macro::TokenStream;
use quote::quote;
use syn::{parse_macro_input, FnArg, GenericArgument, ItemFn, LitStr, Pat, PathArguments, Type};
/// Generate a Route factory from an async function.
#[proc_macro_attribute]
pub fn command(args: TokenStream, item: TokenStream) -> TokenStream {
    let mut f = parse_macro_input!(item as ItemFn);
    if f.sig.asyncness.is_none() || f.sig.inputs.is_empty() {
        return fail(&f.sig, "expected async fn with a CommandContext argument");
    }
    let mut name = f.sig.ident.to_string();
    let mut desc = name.clone();
    let mut sdk: syn::Path = syn::parse_quote!(::lolka);
    let parser = syn::meta::parser(|m| {
        let v = m.value()?.parse::<LitStr>()?.value();
        if m.path.is_ident("sdk") {
            sdk = syn::parse_str(&v)?;
        } else if m.path.is_ident("name") {
            name = v
        } else if m.path.is_ident("description") {
            desc = v
        } else {
            return Err(m.error("expected name, description or sdk"));
        }
        Ok(())
    });
    parse_macro_input!(args with parser);
    let mut options = vec![];
    let mut bindings = vec![];
    let mut args = vec![];
    for arg in f.sig.inputs.iter_mut().skip(1) {
        let FnArg::Typed(a) = arg else {
            return fail(arg, "expected typed argument");
        };
        let Pat::Ident(p) = a.pat.as_ref() else {
            return fail(a, "expected identifier");
        };
        let id = &p.ident;
        let key = id.to_string();
        let mut help = key.clone();
        if let Some(n) = a
            .attrs
            .iter()
            .position(|attr| attr.path().is_ident("description"))
        {
            match a.attrs.remove(n).parse_args::<LitStr>() {
                Ok(s) => help = s.value(),
                Err(e) => return e.to_compile_error().into(),
            }
        }
        let Type::Path(path) = a.ty.as_ref() else {
            return fail(a, "expected owned argument");
        };
        let last = path.path.segments.last().unwrap();
        let required = last.ident != "Option";
        let ty = if required {
            a.ty.as_ref()
        } else {
            let PathArguments::AngleBracketed(g) = &last.arguments else {
                return fail(a, "missing option type");
            };
            let Some(GenericArgument::Type(inner)) = g.args.first() else {
                return fail(a, "invalid option type");
            };
            inner
        };
        let kind = quote!(<#ty as #sdk::Argument>::KIND);
        options
            .push(quote!(.option(#sdk::CommandOption::new(#kind,#key,#help).required(#required))));
        let v = quote!(__lolka_ctx.interaction.option(#key).map(|value|{
            if value.kind!=#kind{return Err(#sdk::Error::other(concat!("wrong option type: ",#key)))}
            <#ty as #sdk::Argument>::parse(value,&__lolka_ctx.interaction)
                .ok_or_else(||#sdk::Error::other(concat!("invalid option: ",#key)))
        }).transpose()?);
        let v = if required {
            quote!(#v.ok_or_else(||#sdk::Error::other(concat!("missing option: ",#key)))?)
        } else {
            v
        };
        bindings.push(quote!(let #id=#v;));
        args.push(id.clone());
    }
    let id = f.sig.ident.clone();
    let vis = f.vis.clone();
    f.vis = syn::Visibility::Inherited;
    quote! {
        #vis fn #id() -> #sdk::Route {
            #f
            #sdk::Route::new(
                #sdk::Command::chat_input(#name, #desc) #(#options)*,
                |__lolka_ctx| async move {
                    #(#bindings)*
                    #id(__lolka_ctx, #(#args),*).await
                }
            )
        }
    }
    .into()
}
fn fail(t: impl quote::ToTokens, msg: &str) -> TokenStream {
    syn::Error::new_spanned(t, msg).to_compile_error().into()
}
