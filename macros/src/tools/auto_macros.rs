use proc_macro2::{TokenStream, TokenTree};
use quote::quote;
use syn::{
    braced, bracketed, parenthesized,
    parse::{Parse, ParseStream},
    token, Expr, Ident, Token, TypePath,
};

#[derive(Clone)]
pub enum AutoMacrosType {
    Struct {
        items: Vec<(Ident, TokenStream)>,
        expand_exprs: Option<Expr>,
    },
    Vec {
        items: Vec<TokenStream>,
    },
    EnumEmpty {
        key: Ident,
    },
    EnumStruct {
        key: Ident,
        items: Vec<(Ident, TokenStream)>,
        expand_exprs: Option<Expr>,
    },
    EnumTuple {
        key: Ident,
        items: Vec<TokenStream>,
    },
    EnumSinglePath {
        key: Ident,
        next_key: TokenStream,
    },
    Value {
        items: Vec<Expr>,
    },
}

#[derive(Clone)]
pub struct AutoMacros {
    pub ty: TypePath,
    pub body: AutoMacrosType,
}

type StructItems = (Vec<(Ident, TokenStream)>, Option<Expr>);

fn parse_struct_items(content: ParseStream) -> syn::Result<StructItems> {
    let mut items = vec![];
    let mut expand_exprs = None;

    while !content.is_empty() {
        if content.peek(Token![..]) {
            if expand_exprs.is_some() {
                return Err(content.error("Expand expression is already set"));
            }

            content.parse::<Token![..]>()?;
            let value: Expr = content.parse()?;
            expand_exprs = Some(value);

            if !content.is_empty() {
                return Err(content.error("Expand expression should be the last"));
            }
            break;
        }

        let key: Ident = content.parse()?;
        content.parse::<Token![:]>()?;

        if content.peek(token::Brace) {
            let inner_content;
            braced!(inner_content in content);
            let inner_content: TokenStream = inner_content.parse()?;
            items.push((
                key,
                quote! {
                    { #inner_content }
                },
            ));
        } else if content.peek(token::Bracket) {
            let inner_content;
            bracketed!(inner_content in content);
            let inner_content: TokenStream = inner_content.parse()?;
            items.push((
                key,
                quote! {
                     [ #inner_content ]
                },
            ));
        } else if content.peek(token::Paren) {
            let inner_content;
            parenthesized!(inner_content in content);
            let inner_content: TokenStream = inner_content.parse()?;
            items.push((
                key,
                quote! {
                    ( #inner_content )
                },
            ));
        } else {
            let value: Expr = content.parse()?;
            items.push((
                key,
                quote! {
                    #value
                },
            ));
        }

        if content.peek(Token![,]) {
            content.parse::<Token![,]>()?;
        }
    }

    Ok((items, expand_exprs))
}

impl Parse for AutoMacros {
    fn parse(input: ParseStream) -> syn::Result<Self> {
        let ty: TypePath = if input.peek(Token![<]) {
            input.parse::<Token![<]>()?;
            let ty: TypePath = input.parse()?;
            input.parse::<Token![>]>()?;
            ty
        } else {
            let ident: Ident = input.parse()?;
            syn::parse_quote!(#ident)
        };

        if input.peek(token::Bracket) {
            let content;
            bracketed!(content in input);
            let tokens: TokenStream = content.parse()?;

            // Split on top-level commas, keeping a trailing comma legal but
            // refusing an empty element (`[1,,2]`) and a `..` element (a range
            // or spread is never an element of a shorthand vector).
            let mut items: Vec<TokenStream> = vec![];
            let mut current: Vec<TokenTree> = vec![];
            for tt in tokens.into_iter() {
                match &tt {
                    TokenTree::Punct(p) if p.as_char() == ',' => {
                        if !current.is_empty() {
                            items.push(current.drain(..).collect());
                        } else {
                            return Err(content.error("empty element in a `[ .. ]` body"));
                        }
                    }
                    TokenTree::Punct(p) if p.as_char() == '.' && current.is_empty() => {
                        return Err(content.error(
                            "`..` is not an element of a `[ .. ]` body: write each element, or spread with an ordinary `vec![..]` expression",
                        ));
                    }
                    _ => current.push(tt),
                }
            }
            if !current.is_empty() {
                items.push(current.into_iter().collect());
            }

            return Ok(AutoMacros {
                ty,
                body: AutoMacrosType::Vec { items },
            });
        }

        if input.peek(token::Brace) {
            // Str { key: ..., ... }
            let content;
            braced!(content in input);
            let (items, expand_exprs) = parse_struct_items(&content)?;

            Ok(AutoMacros {
                ty,
                body: AutoMacrosType::Struct {
                    items,
                    expand_exprs,
                },
            })
        } else if input.peek(Token![::]) {
            // Sth::...

            input.parse::<Token![::]>()?;
            let key: Ident = input.parse()?;

            if input.peek(token::Brace) {
                // Sth::Sth { key: ..., ... }

                let content;
                braced!(content in input);
                let (items, expand_exprs) = parse_struct_items(&content)?;

                Ok(AutoMacros {
                    ty,
                    body: AutoMacrosType::EnumStruct {
                        key,
                        items,
                        expand_exprs,
                    },
                })
            } else if input.peek(token::Paren) {
                // Sth::Sth(key, ...)

                let content;
                parenthesized!(content in input);

                let mut items = vec![];
                while !content.is_empty() {
                    let value: Expr = content.parse()?;
                    items.push(quote! {
                        #value
                    });

                    if content.peek(Token![,]) {
                        content.parse::<Token![,]>()?;
                    }
                }

                Ok(AutoMacros {
                    ty,
                    body: AutoMacrosType::EnumTuple { key, items },
                })
            } else if input.peek(Token![::]) {
                // Sth::Sth::Sth

                input.parse::<Token![::]>()?;
                let next_key: TokenStream = input.parse()?;

                Ok(AutoMacros {
                    ty,
                    body: AutoMacrosType::EnumSinglePath { key, next_key },
                })
            } else {
                // Sth::Sth

                Ok(AutoMacros {
                    ty,
                    body: AutoMacrosType::EnumEmpty { key },
                })
            }
        } else {
            // Sth(...)

            let content;
            parenthesized!(content in input);

            let mut items = vec![];
            while !content.is_empty() {
                let value: Expr = content.parse()?;
                items.push(value);

                if content.peek(Token![,]) {
                    content.parse::<Token![,]>()?;
                }
            }

            Ok(AutoMacros {
                ty,
                body: AutoMacrosType::Value { items },
            })
        }
    }
}
