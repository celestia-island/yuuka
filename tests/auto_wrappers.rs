use yuuka::{auto, derive_enum, derive_struct};

#[test]
fn option_brace_builds_inner() {
    derive_struct!(
        #[derive(PartialEq)]
        Root {
            plain: Inner { b: String },
            maybe?: Inner2 { c: i32 },
        }
    );

    let value = auto!(Root {
        plain: { b: "hello".to_string() },
        maybe: { c: 7 },
    });

    assert_eq!(
        value,
        Root {
            plain: Inner {
                b: "hello".to_string()
            },
            maybe: Some(Inner2 { c: 7 }),
        }
    );
}

#[test]
fn vec_bracket_builds_elements() {
    derive_struct!(
        #[derive(PartialEq)]
        Root {
            items: [Item { name: String }],
            more?: [Item2 { n: i32 }],
        }
    );

    let value = auto!(Root {
        items: [{ name: "a".to_string() }, { name: "b".to_string() }],
        more: [{ n: 1 }],
    });

    assert_eq!(
        value,
        Root {
            items: vec![
                Item {
                    name: "a".to_string()
                },
                Item {
                    name: "b".to_string()
                },
            ],
            more: Some(vec![Item2 { n: 1 }]),
        }
    );
}

#[test]
fn vec_bracket_accepts_expression_elements_and_empty() {
    derive_struct!(
        #[derive(PartialEq)]
        Root {
            items: [Item { name: String }],
        }
    );

    let mixed = auto!(Root {
        items: [{ name: "a".to_string() }, Item { name: "b".to_string() }],
    });
    assert_eq!(
        mixed.items,
        vec![
            Item {
                name: "a".to_string()
            },
            Item {
                name: "b".to_string()
            },
        ]
    );

    let empty = auto!(Root { items: [] });
    assert!(empty.items.is_empty());
}

#[test]
fn enum_variant_wrapped_fields() {
    derive_enum!(
        #[derive(PartialEq)]
        enum Root {
            A {
                inner?: Inner { b: String },
                list: [Item { n: i32 }],
            }
        }
    );

    let value = auto!(Root::A {
        inner: { b: "x".to_string() },
        list: [{ n: 3 }],
    });

    assert_eq!(
        value,
        Root::A {
            inner: Some(Inner { b: "x".to_string() }),
            list: vec![Item { n: 3 }],
        }
    );
}

#[test]
fn angle_type_path_builds_like_ident_form() {
    derive_struct!(
        #[derive(PartialEq)]
        Root { a: i32 }
    );

    assert_eq!(auto!(<Root> { a: 1 }), Root { a: 1 });
}

#[derive(Debug, Clone, PartialEq)]
struct Opaque(u8);

#[test]
fn no_default_struct_without_default_fields() {
    derive_struct!(
        #[derive(PartialEq)]
        #[no_default]
        Root { a: Opaque, b: i32 }
    );

    let value = auto!(Root { a: Opaque(1), b: 2 });
    assert_eq!(value, Root { a: Opaque(1), b: 2 });
    assert_eq!(value.a, Opaque(1));
}

#[test]
fn option_and_vec_anonymous_inline() {
    derive_struct!(
        #[derive(PartialEq)]
        Root {
            a?: { b: String },
            c: [{ d: i32 }],
        }
    );

    let value = auto!(Root {
        a: { b: "x".to_string() },
        c: [{ d: 1 }, { d: 2 }],
    });

    assert_eq!(value.a.unwrap().b, "x");
    assert_eq!(value.c.len(), 2);
    assert_eq!(value.c[1].d, 2);
}

#[test]
fn expression_values_still_pass_through() {
    derive_struct!(
        #[derive(PartialEq)]
        Root {
            maybe?: Inner { c: i32 },
            items: [Item { name: String }],
        }
    );

    let value = auto!(Root {
        maybe: Some(Inner { c: 5 }),
        items: vec![Item {
            name: "z".to_string()
        }],
    });

    assert_eq!(value.maybe, Some(Inner { c: 5 }));
    assert_eq!(
        value.items,
        vec![Item {
            name: "z".to_string()
        }]
    );
}

#[test]
fn enum_variant_option_vec_field() {
    derive_enum!(
        #[derive(PartialEq)]
        enum Root {
            A {
                items?: [Item { n: i32 }],
            },
        }
    );

    let full = auto!(Root::A {
        items: [{ n: 1 }, { n: 2 }],
    });
    assert_eq!(
        full,
        Root::A {
            items: Some(vec![Item { n: 1 }, Item { n: 2 }]),
        }
    );

    let none = auto!(Root::A { items: [] });
    assert_eq!(
        none,
        Root::A {
            items: Some(vec![])
        }
    );
}

#[test]
fn bracket_elements_with_multi_token_expressions_pass_through() {
    derive_struct!(
        #[derive(PartialEq)]
        Root {
            items: [Item { n: i32 }],
        }
    );

    fn pick<T, U>(_t: T, _u: U) -> Item {
        Item { n: 7 }
    }

    // Elements pass through as expressions. A turbofish call as a TOP-LEVEL
    // element is the hard case for the comma split: angle brackets are not a
    // token-tree group, so the commas in `::<i32, i32>(1, 2)` sit at the
    // bracket's own depth and must still be read as part of one element.
    let value = auto!(Root {
        items: [
            pick::<i32, i32>(1, 2),
            { n: 2 },
            Item { n: 3 },
        ],
    });
    assert_eq!(
        value.items,
        vec![Item { n: 7 }, Item { n: 2 }, Item { n: 3 }]
    );
}
