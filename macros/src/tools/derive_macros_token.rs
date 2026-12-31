use proc_macro2::TokenStream;
use quote::quote;
use syn::{
    bracketed, parenthesized,
    parse::{Parse, ParseStream},
    spanned::Spanned,
    token, Ident, Token, TypePath,
};

use super::DeriveAutoMacrosVisibility;

#[derive(Clone, Default)]
pub struct ExtraDeriveMacros {
    pub derive_macros: Vec<TypePath>,
    pub attr_macros: Vec<TokenStream>,
    pub attr_macros_recursive: Vec<TokenStream>,
}

#[derive(Clone, Default)]
pub struct ExtraMacros {
    pub attr_macros: Vec<TokenStream>,
    pub derive_macros: Option<ExtraDeriveMacros>,
    pub macros_visibility: DeriveAutoMacrosVisibility,
    /// no_default attribute: suppress the Default impl derive_struct! would
    /// otherwise generate for the type (a source struct that has none).
    pub no_default: bool,
    /// Span of the first attribute written *before* `#[derive(...)]`.
    ///
    /// On a field such an attribute is applied to the generated field, but
    /// on a type (the root of `derive_struct!` / `derive_enum!`, or an
    /// inline type) it would be silently dropped — type-level parsers use
    /// this span to reject it with a clear error instead.
    pub attr_macros_before_derive_span: Option<proc_macro2::Span>,
}

impl ExtraMacros {
    pub fn extend_derive_macros(&mut self, other: Vec<TypePath>) {
        if let Some(derive_macros) = &mut self.derive_macros {
            derive_macros.derive_macros.extend(other);
        } else {
            self.derive_macros = Some(ExtraDeriveMacros {
                derive_macros: other,
                attr_macros: vec![],
                attr_macros_recursive: vec![],
            });
        }
    }

    pub fn extend_attr_macros(&mut self, other: Vec<TokenStream>) {
        if let Some(derive_macros) = &mut self.derive_macros {
            derive_macros.attr_macros.extend(other);
        } else {
            self.derive_macros = Some(ExtraDeriveMacros {
                derive_macros: vec![],
                attr_macros: other,
                attr_macros_recursive: vec![],
            });
        }
    }

    pub fn extend_attr_macros_recursive(&mut self, other: Vec<TokenStream>) {
        if let Some(derive_macros) = &mut self.derive_macros {
            derive_macros.attr_macros_recursive.extend(other);
        } else {
            self.derive_macros = Some(ExtraDeriveMacros {
                derive_macros: vec![],
                attr_macros: vec![],
                attr_macros_recursive: other,
            });
        }
    }
}

impl Parse for ExtraMacros {
    fn parse(input: ParseStream) -> syn::Result<Self> {
        let mut attr_macros_before_derive = vec![];
        let mut attr_macros_before_derive_span: Option<proc_macro2::Span> = None;
        let mut derive_macros = vec![];
        let mut attr_macros_after_derive = vec![];
        let mut attr_macros_after_derive_recursive = vec![];

        let mut has_export_macro = false;
        let mut has_no_default = false;
        let mut has_parsed_derive = false;

        while input.peek(Token![#]) {
            let hash = input.parse::<Token![#]>()?;
            let bracked_content;
            bracketed!(bracked_content in input);

            let head_ident = bracked_content.parse::<Ident>()?;
            if head_ident == "derive" {
                if bracked_content.peek(token::Paren) {
                    let content;
                    parenthesized!(content in bracked_content);

                    while !content.is_empty() {
                        let item = content.parse::<TypePath>()?;
                        derive_macros.push(item);

                        if content.is_empty() {
                            break;
                        }
                        content.parse::<Token![,]>()?;
                    }
                }

                has_parsed_derive = true;
            } else if head_ident == "macros_recursive" && has_parsed_derive {
                let content;
                parenthesized!(content in bracked_content);

                let token_stream = content.parse::<TokenStream>()?;
                attr_macros_after_derive_recursive.push(token_stream);
            } else if head_ident == "macro_export" {
                has_export_macro = true;
            } else if head_ident == "no_default" {
                // Record the flag wherever it is written so member-level checks
                // can refuse it; written before #[derive(..)] on a type it is
                // also a pre-derive type attribute, which the Y1 rule rejects.
                has_no_default = true;
                if !has_parsed_derive && attr_macros_before_derive_span.is_none() {
                    attr_macros_before_derive_span = Some(hash.span());
                }
            } else if !has_parsed_derive {
                let token_stream = bracked_content.parse::<TokenStream>()?;
                let token_stream = quote! {
                    #head_ident #token_stream
                };
                if attr_macros_before_derive_span.is_none() {
                    attr_macros_before_derive_span = Some(hash.span());
                }
                attr_macros_before_derive.push(token_stream);
            } else {
                let token_stream = bracked_content.parse::<TokenStream>()?;
                let token_stream = quote! {
                    #head_ident #token_stream
                };
                attr_macros_after_derive.push(token_stream);
            }
        }

        if !has_parsed_derive {
            Ok(Self {
                attr_macros: attr_macros_before_derive,
                derive_macros: None,
                macros_visibility: if has_export_macro {
                    DeriveAutoMacrosVisibility::Public
                } else {
                    DeriveAutoMacrosVisibility::PublicOnCrate
                },
                no_default: has_no_default,
                attr_macros_before_derive_span,
            })
        } else {
            Ok(Self {
                attr_macros: attr_macros_before_derive,
                derive_macros: Some(ExtraDeriveMacros {
                    derive_macros,
                    attr_macros: attr_macros_after_derive,
                    attr_macros_recursive: attr_macros_after_derive_recursive,
                }),
                macros_visibility: if has_export_macro {
                    DeriveAutoMacrosVisibility::Public
                } else {
                    DeriveAutoMacrosVisibility::PublicOnCrate
                },
                no_default: has_no_default,
                attr_macros_before_derive_span,
            })
        }
    }
}
