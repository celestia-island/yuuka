use proc_macro::TokenStream;
use quote::quote;
use std::{cell::RefCell, rc::Rc};
use syn::{parse_macro_input, Ident};

mod template;
mod tools;
mod utils;

use template::{
    generate_enums_auto_macros, generate_enums_quote, generate_structs_auto_macros,
    generate_structs_quote,
};
use tools::{
    auto_macros::AutoMacrosType, AutoMacros, DeriveBox, DeriveEnum, DeriveStruct, DeriveVisibility,
    StructName,
};
use utils::flatten;

/// Generate nested structs from a concise DSL-like syntax.
///
/// Supports inline struct definitions, arrays, enums, Option-wrapped fields,
/// custom derives, visibility control, and default values. See the crate-level
/// documentation for full syntax and examples.
#[proc_macro]
pub fn derive_struct(input: TokenStream) -> TokenStream {
    let input = parse_macro_input!(input as DeriveStruct);

    let is_public = input.visibility == DeriveVisibility::Public;
    let macro_visibility = input.extra_macros.macros_visibility;
    let root_ident = match input.ident.clone() {
        StructName::Named(v) => v,
        StructName::Unnamed(_) => {
            return syn::Error::new(
                proc_macro2::Span::call_site(),
                "unnamed root struct is not supported; provide a name for the struct",
            )
            .to_compile_error()
            .into();
        }
    };
    let mod_ident = syn::Ident::new(&format!("__{}", root_ident), root_ident.span());
    let (structs, enums) = match flatten(
        root_ident.to_string(),
        Rc::new(RefCell::new(0)),
        DeriveBox::Struct(Box::new(input.clone())),
    ) {
        Ok(v) => v,
        Err(e) => {
            return syn::Error::new(root_ident.span(), e.to_string())
                .to_compile_error()
                .into();
        }
    };

    let structs_auto_macros = generate_structs_auto_macros(structs.clone(), macro_visibility);
    let enums_auto_macros = generate_enums_auto_macros(enums.clone(), macro_visibility);

    let structs = generate_structs_quote(structs);
    let enums = generate_enums_quote(enums);

    let ret = if is_public {
        quote! {
            #[macro_use]
            #[allow(non_camel_case_types, non_snake_case, non_upper_case_globals, dead_code)]
            pub mod #mod_ident {
                use super::*;

                #( #structs )*
                #( #enums )*

                #( #structs_auto_macros )*
                #( #enums_auto_macros )*
            }

            pub use #mod_ident::*;
        }
    } else {
        quote! {
            #[macro_use]
            #[allow(non_camel_case_types, non_snake_case, non_upper_case_globals, dead_code)]
            pub(crate) mod #mod_ident {
                use super::*;

                #( #structs )*
                #( #enums )*

                #( #structs_auto_macros )*
                #( #enums_auto_macros )*
            }

            pub(crate) use #mod_ident::*;
        }
    };

    ret.into()
}

/// Generate enums (and associated structs) from a concise DSL-like syntax.
///
/// Supports unit variants, tuple variants, and struct variants with inline
/// member definitions. Default values, custom derives, and visibility are
/// controlled via the same syntax as `derive_struct`.
#[proc_macro]
pub fn derive_enum(input: TokenStream) -> TokenStream {
    let input = parse_macro_input!(input as DeriveEnum);

    let is_public = input.visibility == DeriveVisibility::Public;
    let macro_visibility = input.extra_macros.macros_visibility;
    let root_ident = match input.ident.clone() {
        StructName::Named(v) => v,
        StructName::Unnamed(_) => {
            return syn::Error::new(
                proc_macro2::Span::call_site(),
                "unnamed root enum is not supported; provide a name for the enum",
            )
            .to_compile_error()
            .into();
        }
    };
    let mod_ident = syn::Ident::new(&format!("__{}", root_ident), root_ident.span());
    let (structs, enums) = match flatten(
        root_ident.to_string(),
        Rc::new(RefCell::new(0)),
        DeriveBox::Enum(Box::new(input.clone())),
    ) {
        Ok(v) => v,
        Err(e) => {
            return syn::Error::new(root_ident.span(), e.to_string())
                .to_compile_error()
                .into();
        }
    };

    let structs_auto_macros = generate_structs_auto_macros(structs.clone(), macro_visibility);
    let enums_auto_macros = generate_enums_auto_macros(enums.clone(), macro_visibility);

    let structs = generate_structs_quote(structs);
    let enums = generate_enums_quote(enums);

    let ret = if is_public {
        quote! {
            #[macro_use]
            #[allow(non_camel_case_types, non_snake_case, non_upper_case_globals, dead_code)]
            pub mod #mod_ident {
                use super::*;

                #( #structs )*
                #( #enums )*

                #( #structs_auto_macros )*
                #( #enums_auto_macros )*
            }

            pub use #mod_ident::*;
        }
    } else {
        quote! {
            #[macro_use]
            #[allow(non_camel_case_types, non_snake_case, non_upper_case_globals, dead_code)]
            pub(crate) mod #mod_ident {
                use super::*;

                #( #structs )*
                #( #enums )*

                #( #structs_auto_macros )*
                #( #enums_auto_macros )*
            }

            pub(crate) use #mod_ident::*;
        }
    };

    ret.into()
}

/// Construct an instance of a type generated by `derive_struct` or
/// `derive_enum` using a minimal value-only syntax.
///
/// Each field value is automatically routed to the correct generated
/// `__auto_*` helper macro so that nested inline types are constructed
/// transparently.
///
/// A qualified root (`<crate::a::T>`, `<other_crate::T>`) addresses the
/// helper at the crate root of its first segment, which is where
/// `#[macro_export]` puts it. Only an external crate name can be that first
/// segment: `crate`, `self`, `super` and `Self` cannot address an exported
/// helper (a `macro_export` macro cannot be referred to by an in-crate
/// absolute path), so they are refused with a message naming the bare form
/// instead of silently falling back to a bare helper name.
fn auto_helper_macro_path(ty: &syn::TypePath) -> syn::Result<proc_macro2::TokenStream> {
    let last = ty
        .path
        .segments
        .last()
        .expect("a type path has at least one segment");
    let helper = Ident::new(&format!("__auto_{}", last.ident), last.ident.span());

    if ty.path.segments.len() == 1 {
        return Ok(quote!(#helper));
    }

    let first = ty.path.segments[0].ident.clone();
    if matches!(
        first.to_string().as_str(),
        "crate" | "self" | "super" | "Self"
    ) {
        return Err(syn::Error::new(
            first.span(),
            format!(
                "`{first}::` cannot address an exported `__auto_*` helper; use the bare \
                 type name (`auto!({} {{ .. }})` with the helper in scope) or an \
                 external crate name as the first segment",
                last.ident
            ),
        ));
    }

    if ty.path.leading_colon.is_some() {
        Ok(quote!(::#first::#helper))
    } else {
        Ok(quote!(#first::#helper))
    }
}

fn is_brace_literal(tokens: &proc_macro2::TokenStream) -> bool {
    let mut iter = tokens.clone().into_iter();
    matches!(
        (iter.next(), iter.next()),
        (Some(proc_macro2::TokenTree::Group(group)), None)
            if group.delimiter() == proc_macro2::Delimiter::Brace
    )
}

#[proc_macro]
pub fn auto(input: TokenStream) -> TokenStream {
    let input = parse_macro_input!(input as AutoMacros);
    let ty = input.ty.clone();
    let body = input.body;
    let helper_macro = match auto_helper_macro_path(&ty) {
        Ok(tokens) => tokens,
        Err(err) => return err.to_compile_error().into(),
    };

    match body {
        AutoMacrosType::Struct {
            items,
            expand_exprs,
        } => {
            let list = items
                .iter()
                .map(|(key, value)| {
                    quote! {
                        #key: #helper_macro!(#key #value)
                    }
                })
                .collect::<Vec<_>>();

            if let Some(expand_exprs) = expand_exprs {
                quote! {
                    #ty {
                        #( #list ),*,
                        ..#expand_exprs
                    }
                }
                .into()
            } else {
                quote! {
                    #ty {
                        #( #list ),*
                    }
                }
                .into()
            }
        }
        AutoMacrosType::Vec { items } => {
            let elems = items
                .iter()
                .map(|item| {
                    if is_brace_literal(item) {
                        quote! { ::yuuka::auto!(<#ty> #item) }
                    } else {
                        quote! { #item }
                    }
                })
                .collect::<Vec<_>>();

            quote! {
                ::std::vec![ #( #elems ),* ]
            }
            .into()
        }
        AutoMacrosType::EnumEmpty { key } => quote! {
            #ty::#key
        }
        .into(),
        AutoMacrosType::EnumStruct {
            key,
            items,
            expand_exprs,
        } => {
            let list = items
                .iter()
                .map(|(item_key, value)| {
                    quote! {
                        #item_key: #helper_macro!(#key #item_key #value)
                    }
                })
                .collect::<Vec<_>>();

            if let Some(expand_exprs) = expand_exprs {
                quote! {
                    #ty::#key {
                        #( #list ),*,
                        ..#expand_exprs
                    }
                }
                .into()
            } else {
                quote! {
                    #ty::#key {
                        #( #list ),*
                    }
                }
                .into()
            }
        }
        AutoMacrosType::EnumTuple { key, items } => {
            if let [first_item] = items.as_slice() {
                quote! {
                    #ty::#key(#helper_macro!(#key #first_item))
                }
                .into()
            } else {
                let list = items
                    .iter()
                    .enumerate()
                    .map(|(index, item)| {
                        quote! {
                            #helper_macro!(#key #index #item)
                        }
                    })
                    .collect::<Vec<_>>();

                quote! {
                    #ty::#key(#( #list ),*)
                }
                .into()
            }
        }
        AutoMacrosType::EnumSinglePath { key, next_key } => quote! {
            #ty::#key(#helper_macro!(#key 0 #next_key))
        }
        .into(),

        AutoMacrosType::Value { items } => {
            if let [first_item] = items.as_slice() {
                quote! {
                    #first_item
                }
                .into()
            } else {
                let list = items
                    .iter()
                    .enumerate()
                    .map(|(index, item)| {
                        quote! {
                            #helper_macro!(#index #item)
                        }
                    })
                    .collect::<Vec<_>>();

                quote! {
                    (#( #list ),*)
                }
                .into()
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::auto_helper_macro_path;
    use quote::quote;

    fn rendered(ty: proc_macro2::TokenStream) -> String {
        let ty: syn::TypePath = syn::parse2(ty).unwrap();
        auto_helper_macro_path(&ty).unwrap().to_string()
    }

    fn refused(ty: proc_macro2::TokenStream) -> String {
        let ty: syn::TypePath = syn::parse2(ty).unwrap();
        auto_helper_macro_path(&ty).unwrap_err().to_string()
    }

    #[test]
    fn bare_name_uses_the_bare_helper() {
        assert_eq!(rendered(quote!(Root)), "__auto_Root");
    }

    #[test]
    fn external_crate_path_addresses_its_crate_root() {
        assert_eq!(
            rendered(quote!(across_crate_lib::model::Outer)),
            "across_crate_lib :: __auto_Outer"
        );
    }

    #[test]
    fn leading_colon_path_keeps_its_root() {
        assert_eq!(
            rendered(quote!(::across_crate_lib::Outer)),
            ":: across_crate_lib :: __auto_Outer"
        );
    }

    #[test]
    fn bracket_body_refuses_empty_and_range_elements() {
        use crate::tools::AutoMacros;
        let empty = syn::parse2::<AutoMacros>(quote!(<Root> [1, , 2]));
        assert!(empty
            .err()
            .expect("must be rejected")
            .to_string()
            .contains("empty element"),);
        let trailing_ok = syn::parse2::<AutoMacros>(quote!(<Root> [1, 2,]));
        assert!(trailing_ok.is_ok());
        let single_trailing = syn::parse2::<AutoMacros>(quote!(<Root> [1,]));
        assert!(single_trailing.is_ok());
        let range = syn::parse2::<AutoMacros>(quote!(<Root> [..xs]));
        assert!(range
            .err()
            .expect("must be rejected")
            .to_string()
            .contains("is not an element"));
    }

    #[test]
    fn in_crate_roots_are_refused_not_silently_downgraded() {
        for root in ["crate", "self", "super", "Self"] {
            let root = syn::Ident::new(root, proc_macro2::Span::call_site());
            let message = refused(quote!(#root::model::Outer));
            assert!(
                message.contains("cannot address an exported"),
                "{root}: {message}"
            );
        }
    }
}
