//! Structs whose fields all have a default, and the chained setters for the ones apps fill in.

/// Turns what's handed to a setter into the type of its field, so `w(100.0)` and `key("name")` work.
///
/// Not [`Into`], whose many conversions to `f32` would keep `gap(8.0)` from being inferred.
pub trait Arg<T> {
    fn arg(self) -> T;
}

impl<T> Arg<T> for T {
    #[inline(always)]
    fn arg(self) -> T {
        self
    }
}

impl<T> Arg<Option<T>> for T {
    #[inline(always)]
    fn arg(self) -> Option<T> {
        Some(self)
    }
}

/// A struct with `DEFAULT` and [`Default`] from the values written next to its fields.
macro_rules! defaults {
    ($(#[$m:meta])* $v:vis struct $name:ident { $($(#[$fm:meta])* $fv:vis $f:ident: $t:ty = $d:expr),* $(,)? }) => {
        $(#[$m])*
        $v struct $name { $($(#[$fm])* $fv $f: $t),* }

        impl $name {
            pub const DEFAULT: Self = Self { $($f: $d),* };
        }

        impl Default for $name {
            #[inline]
            fn default() -> Self {
                Self::DEFAULT
            }
        }
    };
}

/// [`defaults`] and a chained setter for each field: `style().gap(8.0).pad(12.0)`.
macro_rules! options {
    ($(#[$m:meta])* $v:vis struct $name:ident { $($(#[$fm:meta])* $fv:vis $f:ident: $t:ty = $d:expr),* $(,)? }) => {
        defaults! { $(#[$m])* $v struct $name { $($(#[$fm])* $fv $f: $t = $d),* } }

        impl $name {
            $($(#[$fm])*
            #[inline]
            #[must_use]
            $fv fn $f(mut self, value: impl $crate::Arg<$t>) -> Self {
                self.$f = value.arg();
                self
            })*
        }
    };
}
