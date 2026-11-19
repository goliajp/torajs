//! The compiler's "this feature is not implemented yet" stop.
//!
//! A lowering arm that meets a shape the language allows but tr does
//! not compile yet calls [`unsupported`] instead of `panic!`. The panic
//! hook tells the two apart by the payload's type: an [`Unsupported`]
//! payload is reported as `not yet supported: <feature>` (exit 3), any
//! other payload is an internal error (exit 70).

/// The payload [`unsupported`] panics with; its text names the feature.
pub struct Unsupported(pub String);

/// Stop compiling: `feature` is a named feature tr does not implement yet.
#[cold]
pub fn unsupported(feature: String) -> ! {
    std::panic::panic_any(Unsupported(feature))
}
