use core::any::TypeId;
use core::marker::PhantomData;
use core::mem;

#[cfg(not(feature = "std"))]
use alloc::{boxed::Box, string::String};

#[cfg(feature = "compact_str")]
use compact_str::CompactString;

/// Returns whether both types are the same well-known string type, such that two values are equal exactly when their text is.
///
/// Lifetimes are ignored. The compiler evaluates this while optimizing, so it doesn't cost anything at runtime.
#[inline]
pub(crate) fn are_same_string_type<A, B>() -> bool {
    let a = type_id_ignoring_lifetimes::<A>();

    let is_string = a == TypeId::of::<&str>() || a == TypeId::of::<String>() || a == TypeId::of::<Box<str>>();
    #[cfg(feature = "compact_str")]
    let is_string = is_string || a == TypeId::of::<CompactString>();

    is_string && a == type_id_ignoring_lifetimes::<B>()
}

/// Like [`TypeId::of`], for types which may contain references that aren't `'static`.
///
/// Types which only differ in their lifetimes have the same id, so this must not be used to convert between types.
#[inline]
fn type_id_ignoring_lifetimes<T>() -> TypeId {
    trait Identify {
        fn id(&self) -> TypeId
        where
            Self: 'static;
    }

    impl<T> Identify for PhantomData<T> {
        #[inline]
        fn id(&self) -> TypeId
        where
            Self: 'static,
        {
            TypeId::of::<T>()
        }
    }

    let phantom = PhantomData::<T>;
    let identify: &dyn Identify = &phantom;

    // SAFETY: Both types only differ in the lifetime bound of the trait object, which doesn't affect its layout. The only method
    // doesn't access any data, and the type id it returns doesn't depend on lifetimes.
    #[expect(unsafe_code, reason = "There is no safe way to get the id of a type that isn't static")]
    let identify = unsafe { mem::transmute::<&dyn Identify, &(dyn Identify + 'static)>(identify) };

    identify.id()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Makes sure that the type parameter isn't `'static`.
    fn same_as_borrowed<'a, B>(_text: &'a str) -> bool {
        are_same_string_type::<&'a str, B>()
    }

    #[test]
    fn recognizes_string_types() {
        assert!(are_same_string_type::<&str, &str>());
        assert!(are_same_string_type::<String, String>());
        assert!(are_same_string_type::<Box<str>, Box<str>>());
        #[cfg(feature = "compact_str")]
        assert!(are_same_string_type::<CompactString, CompactString>());

        let text = String::from("text");
        assert!(same_as_borrowed::<&'static str>(&text));
        assert!(!same_as_borrowed::<String>(&text));
    }

    #[test]
    fn rejects_everything_else() {
        struct Custom;

        assert!(!are_same_string_type::<&str, String>());
        assert!(!are_same_string_type::<String, Box<str>>());
        assert!(!are_same_string_type::<Custom, Custom>());
        assert!(!are_same_string_type::<Custom, &str>());
        assert!(!are_same_string_type::<&&str, &&str>());
        assert!(!are_same_string_type::<&[u8], &[u8]>());
    }
}
