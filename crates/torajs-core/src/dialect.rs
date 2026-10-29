//! Which TypeScript grammar a source file is parsed under, keyed on its
//! extension the way TypeScript and Bun key it: `.tsx` and `.jsx` read
//! a `<` that starts an expression as a JSX element, everything else
//! reads it as a type assertion or a generic arrow.

use std::path::Path;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Dialect {
    #[default]
    Ts,
    /// `.tsx` / `.jsx`: no `<T>expr` assertion, and a generic arrow
    /// spells its type parameters so JSX cannot read them (`<T,>`).
    Tsx,
}

impl Dialect {
    pub fn of_path(path: &Path) -> Dialect {
        match path.extension().and_then(|e| e.to_str()) {
            Some("tsx" | "jsx") => Dialect::Tsx,
            _ => Dialect::Ts,
        }
    }
}
