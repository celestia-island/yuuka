use yuuka::auto;

// The glob is the documented cross-crate form: it brings the types AND every
// `#[macro_export]` `__auto_*` helper of the library into scope, so nested
// helpers (anonymous inline types, `Inner`) resolve by bare name. The
// qualified-root case below additionally exercises crate-root addressing.
use across_crate_lib::*;

fn main() {
    let test_struct = auto!(TestStruct {
        a: 1,
        b: "Hello".to_string(),
        c: {
            d: 2,
            e: "World".to_string(),
        }
    });
    assert_eq!(
        test_struct,
        TestStruct {
            a: 1,
            b: "Hello".to_string(),
            c: _TestStruct_0_anonymous {
                d: 2,
                e: "World".to_string(),
            }
        }
    );

    let test_enum = auto!(TestEnum::C::F::H("Hello".to_string()));
    assert_eq!(test_enum, TestEnum::C(C::F(F::H("Hello".to_string()))));

    // Nested helpers reached through the glob: Inner's helper is not imported
    // by name anywhere in this file.
    let outer = auto!(Outer {
        inner: { name: "one".to_string() },
        list: [{ name: "a".to_string() }, { name: "b".to_string() }],
    });
    assert_eq!(
        outer,
        Outer {
            inner: Some(Inner {
                name: "one".to_string()
            }),
            list: vec![
                Inner {
                    name: "a".to_string()
                },
                Inner {
                    name: "b".to_string()
                },
            ],
        }
    );

    // Qualified root: the Outer helper is addressed at across_crate_lib's
    // crate root rather than found by bare name.
    let by_path = auto!(<across_crate_lib::Outer> {
        inner: { name: "two".to_string() },
        list: [],
    });
    assert_eq!(by_path.inner, Some(Inner { name: "two".to_string() }));
    assert!(by_path.list.is_empty());

    println!("across-crate auto! ok");
}
