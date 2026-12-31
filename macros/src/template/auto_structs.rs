use proc_macro2::TokenStream;
use quote::quote;
use syn::Ident;

use crate::tools::{auto_field_kind, AutoFieldKind, DeriveAutoMacrosVisibility, StructsFlatten};

pub(crate) fn generate_structs_auto_macros(
    structs: StructsFlatten,
    macros_visibility: DeriveAutoMacrosVisibility,
) -> Vec<TokenStream> {
    structs
        .iter()
        .map(|(ident, v, _extra_macros)| {
            let rules = v
                .iter()
                .map(|(name, ty, _, _)| match auto_field_kind(ty) {
                    AutoFieldKind::Plain(inner) => quote! {
                        (#name { $($val:tt)+ }) => {
                            ::yuuka::auto!(<#inner> { $($val)+ })
                        };
                    },
                    AutoFieldKind::Option(inner) => quote! {
                        (#name { $($val:tt)+ }) => {
                            ::std::option::Option::Some(::yuuka::auto!(<#inner> { $($val)+ }))
                        };
                    },
                    AutoFieldKind::Vec(elem) => quote! {
                        (#name [ $($val:tt)* ]) => {
                            ::yuuka::auto!(<#elem> [ $($val)* ])
                        };
                    },
                    AutoFieldKind::OptionVec(elem) => quote! {
                        (#name [ $($val:tt)* ]) => {
                            ::std::option::Option::Some(::yuuka::auto!(<#elem> [ $($val)* ]))
                        };
                    },
                })
                .collect::<Vec<_>>();
            let rules = quote! {
                #(#rules)*
            };

            let ident = Ident::new(format!("__auto_{}", ident).as_str(), ident.span());
            if macros_visibility == DeriveAutoMacrosVisibility::Public {
                quote! {
                    #[doc(hidden)]
                    #[macro_export]
                    macro_rules! #ident {
                        () => {};

                        #rules

                        ($name:ident $val:expr) => {
                            $val
                        };
                    }
                }
            } else {
                quote! {
                    #[doc(hidden)]
                    macro_rules! #ident {
                        () => {};

                        #rules

                        ($name:ident $val:expr) => {
                            $val
                        };
                    }
                }
            }
        })
        .collect::<Vec<_>>()
}
