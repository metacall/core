//! inline language loader macros for MetaCall (`py!`, `try_py!`, `node!`, `try_node!`, ...).
//!
//! prefer passing a Rust string literal (especially raw strings like `py!(r#"..."#)`) for
//! multi-line or non-Rust syntax: a single string literal is passed verbatim to
//! `metacall::load(Tag::...).memory(...)`, preserving indentation, comments, single-quoted
//! strings, JS template literals, and operators like `===`.
//!
//! non-string token input is stringified via `TokenStream::to_string()` for backwards
//! compatibility, which flattens whitespace/newlines and follows Rust's lexer rules.

use proc_macro::TokenStream;
use proc_macro2::TokenTree;
use quote::quote;

fn extract_source_expr(input: TokenStream) -> proc_macro2::TokenStream {
    let ts = proc_macro2::TokenStream::from(input);
    let mut iter = ts.clone().into_iter();
    if let (Some(TokenTree::Literal(lit)), None) = (iter.next(), iter.next()) {
        let repr = lit.to_string();
        // Rust `&str` literals start with `"`, `r"`, or `r#` (never `b"`, `c"`, `'`, or digits).
        if repr.starts_with('"') || repr.starts_with("r\"") || repr.starts_with("r#") {
            return quote! { #lit };
        }
    }
    let buffer = ts.to_string();
    quote! { #buffer }
}

macro_rules! gen_inline_macro {
    ($($name:ident, $try_name:ident => $tag:ident),* $(,)?) => (
        $(
            /// loads inline source code into the active MetaCall runtime, panicking on error.
            ///
            /// pass a string literal (`r#"..."#`) to preserve exact whitespace and foreign syntax.
            #[proc_macro]
            pub fn $name(input: TokenStream) -> TokenStream {
                let source = extract_source_expr(input);
                quote! {{
                    ::metacall::load(::metacall::Tag::$tag).memory(#source).unwrap()
                }}
                .into()
            }

            /// loads inline source code into the active MetaCall runtime, returning
            /// `Result<(), metacall::LoadError>`.
            ///
            /// pass a string literal (`r#"..."#`) to preserve exact whitespace and foreign syntax.
            #[proc_macro]
            pub fn $try_name(input: TokenStream) -> TokenStream {
                let source = extract_source_expr(input);
                quote! {{
                    ::metacall::load(::metacall::Tag::$tag).memory(#source)
                }}
                .into()
            }
        )*
    )
}

gen_inline_macro!(
    c, try_c => C,
    cob, try_cob => Cobol,
    cs, try_cs => CSharp,
    dart, try_dart => Dart,
    deno, try_deno => Deno,
    java, try_java => Java,
    jl, try_jl => Julia,
    lua, try_lua => Lua,
    mock, try_mock => Mock,
    node, try_node => NodeJS,
    py, try_py => Python,
    rb, try_rb => Ruby,
    rpc, try_rpc => RPC,
    rs, try_rs => Rust,
    ts, try_ts => TypeScript,
    wasm, try_wasm => Wasm,
);
