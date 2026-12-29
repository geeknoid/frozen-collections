use core::num::{NonZeroI8, NonZeroI16, NonZeroI32, NonZeroIsize, NonZeroU8, NonZeroU16, NonZeroU32, NonZeroUsize};

#[cfg(target_pointer_width = "64")]
use core::num::{NonZeroI64, NonZeroU64};

/// A scalar value with an index in its sequence of possible values.
///
/// This is implemented for integers and characters. Use `#[derive(Scalar)]` for your own enums, and for structs which wrap a
/// single scalar.
pub trait Scalar: Ord + Clone + Copy {
    /// Whether [`index`](Self::index) may return different results for the same value depending on the target's pointer width.
    ///
    /// Code generated on a host for a different target can't rely on the full index of such types. This is conservatively
    /// `true` by default since custom implementations may delegate to types like `isize`. Setting it to `false` when the index
    /// is the same on all targets enables better hashing strategies.
    #[doc(hidden)]
    const TARGET_DEPENDENT_INDEX: bool = true;

    /// Whether even the low bits of [`index`](Self::index) may be different depending on the target's pointer width.
    ///
    /// Generated hash tables rely on these bits.
    #[doc(hidden)]
    const TARGET_DEPENDENT_LOW_BITS: bool = Self::TARGET_DEPENDENT_INDEX;

    /// Returns a value's index into its containing sequence.
    fn index(&self) -> usize;
}

/// Returns the lowest of an enum's discriminants, for use by the `Scalar` derive macro.
///
/// `from_u128` indicates that the discriminants were cast from `u128`, in which case they're compared as such.
///
/// # Panics
///
/// Panics if the distance between the lowest and highest discriminants doesn't fit in a `usize`.
#[doc(hidden)]
#[must_use]
pub const fn lowest_discriminant(discriminants: &[i128], from_u128: bool) -> i128 {
    // flipping the sign bit of numbers cast from `u128` puts them in the right order
    let flipped_bits = if from_u128 { i128::MIN } else { 0 };

    let mut lowest = discriminants[0] ^ flipped_bits;
    let mut highest = lowest;

    let mut i = 1;
    while i < discriminants.len() {
        let discriminant = discriminants[i] ^ flipped_bits;
        if discriminant < lowest {
            lowest = discriminant;
        }
        if discriminant > highest {
            highest = discriminant;
        }
        i += 1;
    }

    assert!(
        highest.abs_diff(lowest) <= usize::MAX as u128,
        "the enum's discriminants are too far apart for Scalar"
    );

    lowest ^ flipped_bits
}

macro_rules! impl_unsigned_scalar {
    ($($t:ty),*) => {
        $(
            impl Scalar for $t {
                const TARGET_DEPENDENT_INDEX: bool = false;

                #[inline]
                #[allow(clippy::allow_attributes, clippy::cast_possible_truncation, trivial_numeric_casts, reason = "macro instantiations vary")]
                fn index(&self) -> usize {
                    *self as usize
                }
            }
        )*
    };
}

macro_rules! impl_signed_scalar {
    ($($t:ty: $unsigned_ty:ty: $mask:expr, $target_dependent:expr);*) => {
        $(
            impl Scalar for $t {
                const TARGET_DEPENDENT_INDEX: bool = $target_dependent;
                const TARGET_DEPENDENT_LOW_BITS: bool = false;

                #[inline]
                #[allow(clippy::allow_attributes, clippy::cast_sign_loss, clippy::cast_possible_truncation, trivial_numeric_casts, reason = "macro instantiations vary")]
                fn index(&self) -> usize {
                    ((*self as $unsigned_ty) ^ $mask) as usize
                }
            }
        )*
    };
}

macro_rules! impl_unsigned_nz_scalar {
    ($($t:ty),*) => {
        $(
            impl Scalar for $t {
                const TARGET_DEPENDENT_INDEX: bool = false;

                #[inline]
                #[allow(clippy::allow_attributes, clippy::cast_possible_truncation, trivial_numeric_casts, reason = "macro instantiations vary")]
                fn index(&self) -> usize {
                    (*self).get() as usize
                }
            }
        )*
    };
}

macro_rules! impl_signed_nz_scalar {
    ($($t:ty: $unsigned_ty:ty: $mask:expr, $target_dependent:expr);*) => {
        $(
            impl Scalar for $t {
                const TARGET_DEPENDENT_INDEX: bool = $target_dependent;
                const TARGET_DEPENDENT_LOW_BITS: bool = false;

                #[inline]
                #[allow(clippy::allow_attributes, clippy::cast_sign_loss, clippy::cast_possible_truncation, trivial_numeric_casts, reason = "macro instantiations vary")]
                fn index(&self) -> usize {
                    (((*self).get() as $unsigned_ty) ^ $mask) as usize
                }
            }
        )*
    };
}

impl_unsigned_scalar!(char);

#[cfg(target_pointer_width = "64")]
impl_unsigned_scalar!(u8, u16, u32, u64, usize);
#[cfg(target_pointer_width = "64")]
impl_signed_scalar!(i8:u8:0x80, false; i16:u16:0x8000, false; i32:u32:0x8000_0000, false; i64:u64:0x8000_0000_0000_0000, false; isize:usize:0x8000_0000_0000_0000, true);
#[cfg(target_pointer_width = "64")]
impl_unsigned_nz_scalar!(NonZeroU8, NonZeroU16, NonZeroU32, NonZeroU64, NonZeroUsize);
#[cfg(target_pointer_width = "64")]
impl_signed_nz_scalar!(NonZeroI8:u8:0x80, false; NonZeroI16:u16:0x8000, false; NonZeroI32:u32:0x8000_0000, false; NonZeroI64:u64:0x8000_0000_0000_0000, false; NonZeroIsize:usize:0x8000_0000_0000_0000, true);

#[cfg(target_pointer_width = "32")]
impl_unsigned_scalar!(u8, u16, u32, usize);
#[cfg(target_pointer_width = "32")]
impl_signed_scalar!(i8:u8:0x80, false; i16:u16:0x8000, false; i32:u32:0x8000_0000, false; isize:usize:0x8000_0000, true);
#[cfg(target_pointer_width = "32")]
impl_unsigned_nz_scalar!(NonZeroU8, NonZeroU16, NonZeroU32, NonZeroUsize);
#[cfg(target_pointer_width = "32")]
impl_signed_nz_scalar!(NonZeroI8:u8:0x80, false; NonZeroI16:u16:0x8000, false; NonZeroI32:u32:0x8000_0000, false; NonZeroIsize:usize:0x8000_0000, true);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_pointer_sized_signed_types_have_target_dependent_index() {
        const {
            assert!(isize::TARGET_DEPENDENT_INDEX && NonZeroIsize::TARGET_DEPENDENT_INDEX);
            assert!(!isize::TARGET_DEPENDENT_LOW_BITS && !NonZeroIsize::TARGET_DEPENDENT_LOW_BITS);
            assert!(!usize::TARGET_DEPENDENT_INDEX && !NonZeroUsize::TARGET_DEPENDENT_INDEX);
            assert!(!i32::TARGET_DEPENDENT_INDEX && !NonZeroI32::TARGET_DEPENDENT_INDEX);
            assert!(!char::TARGET_DEPENDENT_INDEX);
        }
    }

    #[test]
    fn lowest_discriminant_is_found_anywhere() {
        assert_eq!(lowest_discriminant(&[7], false), 7);
        assert_eq!(lowest_discriminant(&[-3, 0, 9], false), -3);
        assert_eq!(lowest_discriminant(&[5, -8, 9], false), -8);
        assert_eq!(lowest_discriminant(&[9, 5, 2], false), 2);
        assert_eq!(lowest_discriminant(&[4, 4 + usize::MAX as i128], false), 4);
    }

    #[test]
    fn lowest_unsigned_discriminant_is_found_anywhere() {
        assert_eq!(lowest_discriminant(&[9, 5, 2], true), 2);
        assert_eq!(lowest_discriminant(&[-1, -3], true), -3);
        assert_eq!(lowest_discriminant(&[i128::MIN + 5, i128::MAX - 2, i128::MIN], true), i128::MAX - 2);
    }

    #[test]
    #[should_panic(expected = "too far apart")]
    fn discriminants_must_not_be_too_far_apart() {
        _ = lowest_discriminant(&[0, usize::MAX as i128, -1], false);
    }

    #[test]
    #[should_panic(expected = "too far apart")]
    fn unsigned_discriminants_must_not_be_too_far_apart() {
        // these are 0 and `u128::MAX`
        _ = lowest_discriminant(&[0, -1], true);
    }

    #[test]
    #[should_panic(expected = "too far apart")]
    fn signed_discriminants_are_not_compared_as_unsigned() {
        _ = lowest_discriminant(&[i128::MIN, i128::MAX], false);
    }

    #[test]
    fn characters_use_their_code_points() {
        assert_eq!('\0'.index(), 0);
        assert_eq!('a'.index(), 0x61);
        assert_eq!(char::MAX.index(), 0x10_FFFF);
    }
}
