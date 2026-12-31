use yuuka::{derive_enum, derive_struct};

extern crate self as across_crate_lib;

derive_struct!(
    #[derive(PartialEq)]
    #[macro_export] // After the derive macros.
    pub TestStruct {
        a: i32,
        b: String,
        c: {
            d: i32,
            e: String,
        }
    }
);

derive_enum!(
    #[macro_export] // Behind the derive macros.
    #[derive(PartialEq)]
    pub enum TestEnum {
        A(i32),
        B(String),
        C(enum C {
            D(i32),
            E(String),
            F(enum F {
                G(i32),
                H(String),
            }),
        })
    }
);

derive_struct!(
    #[derive(PartialEq)]
    #[macro_export]
    pub Inner {
        name: String,
    }
);

// Field types are written as crate-qualified paths, the form a consumer can
// resolve (a relative `super::Inner` would expand at the consumer's site).
derive_struct!(
    #[derive(PartialEq)]
    #[macro_export]
    pub Outer {
        inner: Option<across_crate_lib::Inner>,
        list: Vec<across_crate_lib::Inner>,
    }
);

derive_enum!(
    #[macro_export]
    #[derive(PartialEq)]
    pub enum Action {
        Emit { items: Vec<across_crate_lib::Inner>, tag?: String },
    }
);
