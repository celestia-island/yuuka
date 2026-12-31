use anyhow::Result;
use proc_macro2::TokenStream;
use quote::quote;
use syn::{Expr, Ident, TypePath};

pub(crate) mod auto_macros;
pub(crate) mod derive_enum;
pub(crate) mod derive_enum_items;
pub(crate) mod derive_macros_token;
pub(crate) mod derive_struct;
pub(crate) mod derive_struct_items;

pub(crate) use auto_macros::AutoMacros;
pub(crate) use derive_enum::DeriveEnum;
pub(crate) use derive_enum_items::DeriveEnumItems;
pub(crate) use derive_macros_token::ExtraMacros;
pub(crate) use derive_struct::DeriveStruct;
pub(crate) use derive_struct_items::DeriveStructItems;

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum DeriveVisibility {
    Public,
    #[default]
    PublicOnCrate,
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum DeriveAutoMacrosVisibility {
    Public,
    #[default]
    PublicOnCrate,
}

/// Rejects attributes written before `#[derive(...)]` on a type.
///
/// Flatten only carries the attribute bucket that follows `#[derive(..)]`
/// onto a generated *type*; an attribute placed before the derive would be
/// silently dropped (quality-scan finding Y1), so it is rejected with an
/// error pointing at the attribute instead. Field-level attributes are
/// parsed separately (`DeriveStructItems` / `DeriveEnumItems`) and keep
/// their pre-derive placement.
pub(crate) fn reject_attributes_before_derive(extra_macros: &ExtraMacros) -> syn::Result<()> {
    match extra_macros.attr_macros_before_derive_span {
        Some(span) => Err(syn::Error::new(
            span,
            "this attribute is written before `#[derive(..)]`, so it would be silently dropped: \
             type attributes must be placed after `#[derive(..)]` \
             (or attached to the field they belong to)",
        )),
        None => Ok(()),
    }
}

/// `#[no_default]` is a type attribute; on a field it would be consumed by the
/// member parser and silently vanish from the generated item.
pub(crate) fn reject_no_default_on_members(members: &StructMembers) -> syn::Result<()> {
    for (_, _, _, _, extra_macros) in members {
        if extra_macros.no_default {
            return Err(syn::Error::new(
                extra_macros
                    .attr_macros_before_derive_span
                    .unwrap_or_else(proc_macro2::Span::call_site),
                "#[no_default] is a type attribute: write it after #[derive(...)] on the struct, \
                 not on a field or variant",
            ));
        }
    }
    Ok(())
}

pub(crate) fn reject_no_default_on_enum_members(members: &EnumMembers) -> syn::Result<()> {
    for (_, value, extra_macros) in members {
        if extra_macros.no_default {
            return Err(syn::Error::new(
                extra_macros
                    .attr_macros_before_derive_span
                    .unwrap_or_else(proc_macro2::Span::call_site),
                "#[no_default] is a type attribute: write it after #[derive(...)] on the struct, \
                 not on a field or variant",
            ));
        }
        if let EnumValue::Struct(fields) = value {
            reject_no_default_on_members(fields)?;
        }
    }
    Ok(())
}

#[derive(Clone)]
pub(crate) enum DefaultValue {
    None,
    Single(Box<Expr>),
    Array(Vec<Expr>),
}

impl PartialEq for DefaultValue {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (DefaultValue::None, DefaultValue::None) => true,
            (DefaultValue::Single(a), DefaultValue::Single(b)) => {
                quote!(#a).to_string() == quote!(#b).to_string()
            }
            (DefaultValue::Array(a), DefaultValue::Array(b)) => {
                let a: Vec<String> = a.iter().map(|e| quote!(#e).to_string()).collect();
                let b: Vec<String> = b.iter().map(|e| quote!(#e).to_string()).collect();
                a == b
            }
            _ => false,
        }
    }
}

#[derive(Debug, Clone)]
pub(crate) enum StructName {
    Named(Ident),
    Unnamed(Option<(String, usize)>),
}

impl StructName {
    pub(crate) fn to_ident(&self) -> Result<Ident, syn::Error> {
        Ok(match self {
            StructName::Named(v) => v.clone(),
            StructName::Unnamed(Some((root_name, v))) => Ident::new(
                &format!("_{}_{}_anonymous", root_name, v),
                proc_macro2::Span::call_site(),
            ),
            _ => {
                return Err(syn::Error::new(
                    proc_macro2::Span::call_site(),
                    "Unnamed struct is not supported",
                ))
            }
        })
    }

    pub(crate) fn pin_unique_id(&self, root_name: String, unique_id: usize) -> Self {
        match self {
            StructName::Named(v) => StructName::Named(v.clone()),
            StructName::Unnamed(v) => {
                if let Some(v) = v {
                    StructName::Unnamed(Some(v.clone()))
                } else {
                    StructName::Unnamed(Some((root_name, unique_id)))
                }
            }
        }
    }
}

#[derive(Clone)]
pub(crate) enum StructType {
    Static(TypePath),
    InlineStruct(Box<DeriveStruct>),
    InlineEnum(Box<DeriveEnum>),
}

#[derive(Clone)]
pub(crate) enum EnumValue {
    Empty,
    Tuple(Vec<(StructType, ExtraTypeWrapper)>),
    Struct(StructMembers),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum ExtraTypeWrapper {
    Default,
    Vec,
    Option,
    OptionVec,
}

#[derive(Clone)]
pub(crate) struct ExtraMacrosFlatten {
    pub(crate) derive_macros: Vec<TypePath>,
    pub(crate) attr_macros: Vec<TokenStream>,
    /// no_default attribute: the generated struct must not gain a Default impl.
    pub(crate) no_default: bool,
}

#[derive(Clone)]
pub(crate) enum AutoFieldKind {
    Plain(TypePath),
    Option(TypePath),
    Vec(TypePath),
    OptionVec(TypePath),
}

fn auto_wrapper_inner<'a>(ty: &'a TypePath, name: &str) -> Option<&'a TypePath> {
    if ty.qself.is_some() || ty.path.leading_colon.is_some() || ty.path.segments.len() != 1 {
        return None;
    }
    let segment = &ty.path.segments[0];
    if segment.ident != name {
        return None;
    }
    let syn::PathArguments::AngleBracketed(arguments) = &segment.arguments else {
        return None;
    };
    if arguments.args.len() != 1 {
        return None;
    }
    match &arguments.args[0] {
        syn::GenericArgument::Type(syn::Type::Path(inner)) => Some(inner),
        _ => None,
    }
}

/// How auto! should read a brace/bracket shorthand for a field of this type:
/// as an inner type, as Some(...) of one, or as a vec![...] of one.
pub(crate) fn auto_field_kind(ty: &TypePath) -> AutoFieldKind {
    if let Some(inner) = auto_wrapper_inner(ty, "Option") {
        if let Some(element) = auto_wrapper_inner(inner, "Vec") {
            return AutoFieldKind::OptionVec(element.clone());
        }
        return AutoFieldKind::Option(inner.clone());
    }
    if let Some(inner) = auto_wrapper_inner(ty, "Vec") {
        return AutoFieldKind::Vec(inner.clone());
    }
    AutoFieldKind::Plain(ty.clone())
}

pub(crate) type StructMembers = Vec<(
    Ident,
    StructType,
    ExtraTypeWrapper,
    DefaultValue,
    ExtraMacros,
)>;
pub(crate) type EnumMembers = Vec<(Ident, EnumValue, ExtraMacros)>;

#[derive(Clone)]
pub(crate) enum EnumValueFlatten {
    Empty,
    Tuple(Vec<TypePath>),
    Struct(Vec<(Ident, TypePath, DefaultValue, Vec<TokenStream>)>),
}
pub(crate) type StructsFlatten = Vec<(
    Ident,
    Vec<(Ident, TypePath, DefaultValue, Vec<TokenStream>)>,
    ExtraMacrosFlatten,
)>;
pub(crate) type EnumsFlatten = Vec<(
    Ident,
    Vec<(Ident, EnumValueFlatten, Vec<TokenStream>)>,
    DefaultValue,
    ExtraMacrosFlatten,
)>;

#[derive(Clone)]
pub(crate) enum DeriveBox {
    Struct(Box<DeriveStruct>),
    Enum(Box<DeriveEnum>),
}
