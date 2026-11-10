//! The vocabulary of a global's row: where it comes from, and what
//! its value is.

use torajs_target::Profile;

/// A set of target profiles a row lists.
#[derive(Clone, Copy)]
pub(crate) enum Hosts {
    Every,
    Os,
}

impl Hosts {
    pub(super) fn profiles(self) -> &'static [Profile] {
        match self {
            Hosts::Every => &[Profile::Native, Profile::Wasi, Profile::Freestanding],
            Hosts::Os => &[Profile::Native, Profile::Wasi],
        }
    }
}

/// Where a global comes from, and so which targets have it.
#[derive(Clone, Copy)]
pub(crate) enum Layer {
    /// ECMA-262: every target.
    Es,
    /// The WinterTC Minimum Common API: the listed profiles.
    WebMin(Hosts),
    /// Node / Bun host surface: the listed profiles.
    Host(Hosts),
}

/// The `typeof` of a primitive global.
#[derive(Clone, Copy)]
pub(crate) enum Typeof {
    Undefined,
    Number,
}

/// What the global's value is.
#[derive(Clone, Copy)]
pub(crate) enum Kind {
    Constructor,
    /// A plain object holding statics (`Math`, `process`).
    Namespace,
    Function,
    /// A primitive value, with its `typeof`.
    Value(Typeof),
}
