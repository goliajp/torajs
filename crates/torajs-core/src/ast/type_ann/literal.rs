//! The value of a literal type (TS §3.2.10).

/// The value of a literal type (TS §3.2.10).
#[derive(Debug, Clone, PartialEq)]
pub enum Lit {
    Str(torajs_wtf8::Wtf8Buf),
    Num(f64),
    Bool(bool),
}

impl Lit {
    /// The literal an expression spells, if it is one.
    pub(crate) fn of_expr(e: &crate::ast::Expr) -> Option<Lit> {
        use crate::ast::Expr;
        match e {
            Expr::String(s) => Some(Lit::Str(s.clone())),
            Expr::Number(n) => Some(Lit::Num(*n)),
            Expr::Bool(b) => Some(Lit::Bool(*b)),
            _ => None,
        }
    }
}
