// The zero-helper-import consumer: only the TYPES are imported, no `__auto_*`
// helper at all. Every nested `Inner` literal and the root itself therefore
// only work through crate-root addressing of the qualified paths the library
// wrote its field types with. The glob entry (across_crate_entry) cannot tell
// that apart from bare-name lookup; this one can.
use across_crate_lib::{Action, Inner, Outer};
use yuuka::auto;

fn main() {
    let outer = auto!(<across_crate_lib::Outer> {
        inner: { name: "one".to_string() },
        list: [{ name: "a".to_string() }, Inner { name: "b".to_string() }],
    });
    assert_eq!(
        outer,
        Outer {
            inner: Some(Inner { name: "one".to_string() }),
            list: vec![
                Inner { name: "a".to_string() },
                Inner { name: "b".to_string() },
            ],
        }
    );

    // Enum struct variant reached by a qualified root: Vec<Inner> bracket
    // shorthand and an ordinary Some(..) expression passing through untouched.
    let action = auto!(<across_crate_lib::Action>::Emit {
        items: [{ name: "x".to_string() }],
        tag: Some("t".to_string()),
    });
    assert_eq!(
        action,
        Action::Emit {
            items: vec![Inner { name: "x".to_string() }],
            tag: Some(String::from("t")),
        }
    );

    let empty = auto!(<across_crate_lib::Action>::Emit { items: [], tag: None });
    assert_eq!(
        empty,
        Action::Emit {
            items: vec![],
            tag: None,
        }
    );

    println!("across-crate auto! (zero helper imports) ok");
}
