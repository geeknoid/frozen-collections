#![expect(missing_docs, reason = "Tests")]

use core::fmt::Debug;
use frozen_collections::*;
use frozen_collections_core::macros::derive_scalar_macro;
use quote::quote;

#[derive(Scalar, Copy, Ord, PartialOrd, Eq, PartialEq, Clone)]
enum Color {
    Red,
    Green,
    Blue,
}

#[test]
fn test_derive_scalar() {
    _ = derive_scalar_macro(quote!(
        enum Color {
            Red,
            Green,
            Blue,
        }
    ))
    .unwrap();

    assert_eq!(Color::index(&Color::Red), 0);
    assert_eq!(Color::index(&Color::Green), 1);
    assert_eq!(Color::index(&Color::Blue), 2);

    // Indices come from declaration order, so they're the same on all targets.
    const { assert!(!Color::TARGET_DEPENDENT_INDEX) };
}

/// Checks that indices are in the same order as the values, and that lookups work in all kinds of scalar collections.
fn check<T: Scalar + Debug>(values: &[T], indices: &[usize]) {
    assert_eq!(values.iter().map(Scalar::index).collect::<Vec<_>>(), indices);

    let mut sorted = values.to_vec();
    sorted.sort_unstable();
    assert!(sorted.is_sorted_by_key(Scalar::index), "{sorted:?}");

    for count in 0..=values.len() {
        let (present, missing) = values.split_at(count);
        let map: FzScalarMap<T, usize> = present.iter().enumerate().map(|(i, value)| (*value, i)).collect();
        let set: FzScalarSet<T> = present.iter().copied().collect();

        for (i, value) in present.iter().enumerate() {
            assert_eq!(map.get(value), Some(&i), "{value:?}");
            assert!(set.contains(value), "{value:?}");
        }

        for value in missing {
            assert_eq!(map.get(value), None, "{value:?}");
            assert!(!set.contains(value), "{value:?}");
        }
    }
}

#[derive(Scalar, Copy, Ord, PartialOrd, Eq, PartialEq, Clone, Debug)]
#[repr(u16)]
enum Status {
    Ok = 200,
    Created,
    NoContent = 204,
    NotFound = 404,
    BadRequest = 400,
    InternalError = 500,
}

#[test]
fn enums_with_discriminants() {
    use Status::*;
    check(
        &[Ok, Created, NoContent, NotFound, BadRequest, InternalError],
        &[0, 1, 4, 204, 200, 300],
    );
    const { assert!(!Status::TARGET_DEPENDENT_INDEX && !Status::TARGET_DEPENDENT_LOW_BITS) };

    let names = fz_scalar_map!({ Ok: "ok", NotFound: "not found", BadRequest: "bad request" });
    assert_eq!(names.get(&NotFound), Some(&"not found"));
    assert_eq!(names.get(&Created), None);
}

#[test]
fn enums_with_negative_discriminants() {
    #[derive(Scalar, Copy, Ord, PartialOrd, Eq, PartialEq, Clone, Debug)]
    enum Code {
        Fine,
        Denied = -1,
        Missing = -2,
        Busy = -11,
        Odd = 7,
    }

    check(
        &[Code::Fine, Code::Denied, Code::Missing, Code::Busy, Code::Odd],
        &[11, 10, 9, 0, 18],
    );
}

#[test]
fn enums_with_computed_discriminants() {
    const LAST: u32 = 31;

    #[derive(Scalar, Copy, Ord, PartialOrd, Eq, PartialEq, Clone, Debug)]
    #[repr(u32)]
    enum Flag {
        A = 1,
        B = 1 << 1,
        C = 1 << 2,
        Last = 1 << LAST,
    }

    check(&[Flag::A, Flag::B, Flag::C, Flag::Last], &[0, 1, 3, (1 << 31) - 1]);
    const { assert!(Flag::TARGET_DEPENDENT_INDEX && Flag::TARGET_DEPENDENT_LOW_BITS) };
}

#[test]
#[expect(clippy::enum_clike_unportable_variant, reason = "Testing the extremes")]
fn enums_with_the_largest_range() {
    #[derive(Scalar, Copy, Ord, PartialOrd, Eq, PartialEq, Clone, Debug)]
    #[repr(usize)]
    enum Unsigned {
        Low = 0,
        High = usize::MAX,
    }

    #[derive(Scalar, Copy, Ord, PartialOrd, Eq, PartialEq, Clone, Debug)]
    enum Signed {
        Low = isize::MIN,
        Middle = 0,
        High = isize::MAX,
    }

    check(&[Unsigned::Low, Unsigned::High], &[0, usize::MAX]);
    check(
        &[Signed::Low, Signed::Middle, Signed::High],
        &[0, 1 << (usize::BITS - 1), usize::MAX],
    );
}

#[test]
fn enums_with_128_bit_discriminants() {
    #[derive(Scalar, Copy, Ord, PartialOrd, Eq, PartialEq, Clone, Debug)]
    #[repr(u128)]
    enum Unsigned {
        A = (1 << 127) - 1,
        B = 1 << 127,
        C,
    }

    #[derive(Scalar, Copy, Ord, PartialOrd, Eq, PartialEq, Clone, Debug)]
    #[repr(i128)]
    enum Signed {
        A = i128::MIN,
        B = i128::MIN + 2,
    }

    check(&[Unsigned::A, Unsigned::B, Unsigned::C], &[0, 1, 2]);
    check(&[Signed::A, Signed::B], &[0, 2]);
}

#[test]
fn enums_with_discriminants_from_macros() {
    macro_rules! codes {
        ($name:ident { $($variant:ident = $value:expr),* }) => {
            #[derive(Scalar, Copy, Ord, PartialOrd, Eq, PartialEq, Clone, Debug)]
            enum $name { $($variant = $value),* }
        };
    }

    codes!(Codes { A = 10, B = 5 + 1 });
    check(&[Codes::A, Codes::B], &[4, 0]);
    const { assert!(!Codes::TARGET_DEPENDENT_INDEX) };
}

#[test]
fn structs() {
    #[derive(Scalar, Copy, Ord, PartialOrd, Eq, PartialEq, Clone, Debug)]
    struct UserId(u32);

    #[derive(Scalar, Copy, Ord, PartialOrd, Eq, PartialEq, Clone, Debug)]
    struct Offset {
        value: i16,
    }

    #[derive(Scalar, Copy, Ord, PartialOrd, Eq, PartialEq, Clone, Debug)]
    struct LastStatus(Status);

    #[derive(Scalar, Copy, Ord, PartialOrd, Eq, PartialEq, Clone, Debug)]
    struct Wrapper<T>(T);

    trait HasKey: Ord + Copy {
        type Key: Scalar + Debug;
    }

    impl HasKey for () {
        type Key = u8;
    }

    #[derive(Scalar, Copy, Ord, PartialOrd, Eq, PartialEq, Clone, Debug)]
    struct KeyOf<T: HasKey>(T::Key);

    #[derive(Scalar, Copy, Ord, PartialOrd, Eq, PartialEq, Clone, Debug)]
    struct WrapperWithBounds<T>(Wrapper<T>)
    where
        T: Send;

    check(&[UserId(3), UserId(5), UserId(4), UserId(1_000_000)], &[3, 5, 4, 1_000_000]);
    check(&[Offset { value: -1 }, Offset { value: 1 }], &[0x7fff, 0x8001]);
    check(&[LastStatus(Status::Created), LastStatus(Status::Ok)], &[1, 0]);
    check(&[Wrapper('b'), Wrapper('a')], &[0x62, 0x61]);
    check(&[WrapperWithBounds(Wrapper(7_u8)), WrapperWithBounds(Wrapper(9))], &[7, 9]);

    check(&[KeyOf::<()>(2), KeyOf(1)], &[2, 1]);

    let names = fz_scalar_map!({ UserId(1): "one", UserId(7): "seven" });
    assert_eq!(names.get(&UserId(7)), Some(&"seven"));
    assert_eq!(names.get(&UserId(2)), None);
}

#[test]
fn packed_structs() {
    #[derive(Scalar, Copy, Ord, PartialOrd, Eq, PartialEq, Clone, Debug)]
    #[repr(C, packed)]
    struct Id(u32);

    #[derive(Scalar, Copy, Ord, PartialOrd, Eq, PartialEq, Clone, Debug)]
    #[repr(C, packed)]
    struct Wrapper<T>(T);

    check(&[Id(3), Id(1)], &[3, 1]);
    check(&[Wrapper(3_u16), Wrapper(1)], &[3, 1]);
}

#[test]
fn structs_with_fields_that_are_not_always_scalars() {
    #[derive(Copy, Ord, PartialOrd, Eq, PartialEq, Clone, Debug)]
    struct Inner<const N: usize>(u8);

    impl Scalar for Inner<1> {
        fn index(&self) -> usize {
            self.0.index()
        }
    }

    #[derive(Scalar, Copy, Ord, PartialOrd, Eq, PartialEq, Clone, Debug)]
    struct Wrapper<const N: usize>(Inner<N>);

    check(&[Wrapper::<1>(Inner(3)), Wrapper(Inner(1))], &[3, 1]);
}

#[test]
fn structs_depend_on_the_target_like_their_field() {
    #[derive(Scalar, Copy, Ord, PartialOrd, Eq, PartialEq, Clone, Debug)]
    struct Wrapper<T>(T);

    const {
        assert!(!Wrapper::<u32>::TARGET_DEPENDENT_INDEX && !Wrapper::<u32>::TARGET_DEPENDENT_LOW_BITS);
        assert!(Wrapper::<isize>::TARGET_DEPENDENT_INDEX && !Wrapper::<isize>::TARGET_DEPENDENT_LOW_BITS);
    };
}
