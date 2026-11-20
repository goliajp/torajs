//! The second exit check: one source expression written twice.
//!
//! A compound assignment comes out of the parser as `t = t op v` and a
//! logical one as `t ?? (t = v)`, where the re-read `t` shares the
//! target's object and key nodes. Printed as is, `a[f()] += 1` becomes
//! `a[f()] = a[f()] + 1`: the source calls `f` once, the output twice.
//! The tree says so directly, without looking at names: a node the
//! formatter writes a second time is a sub-expression the source
//! evaluated once. That is harmless only for a leaf whose evaluation
//! has no effect and yields the same value each time; anything else
//! (a call, an update, a property read that may run a getter, a regex
//! literal that makes a new object) refuses the file.

use crate::ast::{Expr, ExprId};

use super::Formatter;

impl Formatter<'_> {
    /// Record that `eid` is being written; refuse the file when it was
    /// written before and evaluating it again could be told apart.
    pub(super) fn note_written(&mut self, eid: ExprId) {
        if self.written.insert(eid) || self.refused.is_some() {
            return;
        }
        if !rereadable(self.ast.get_expr(eid)) {
            self.refused = Some((self.pos, "rewritten statement".to_string()));
        }
    }
}

/// A node that evaluates to the same value with no effect however
/// often it is evaluated.
fn rereadable(e: &Expr) -> bool {
    matches!(
        e,
        Expr::Ident(_)
            | Expr::This
            | Expr::NewTarget
            | Expr::Number(_)
            | Expr::String(_)
            | Expr::BigInt { .. }
            | Expr::Bool(_)
            | Expr::Null
            | Expr::Uninit
            | Expr::Elision
    )
}

#[cfg(test)]
mod tests {
    use super::super::{FormatError, format};

    fn refused_at(src: &str) -> u32 {
        match format(src) {
            Err(e @ FormatError::Unrenderable { line, .. }) => {
                let msg = e.to_string();
                assert!(msg.contains("rewritten statement"), "{msg}");
                line
            }
            other => panic!("{src}: expected a refusal, got {other:?}"),
        }
    }

    #[test]
    fn a_target_written_twice_refuses_the_file() {
        let pre = "let a = [[1]]\nlet o = { p: { q: 1 } }\nlet i = 0\n\
                   function f() {\n  return 0\n}\nfunction g() {\n  return o\n}\n";
        let lines = pre.lines().count() as u32 + 1;
        for stmt in [
            // a call in the key
            "a[f()] += 1",
            // a property read on the way to the target may run a getter
            "o.p.q += 1",
            // a call as the receiver
            "g().p += 1",
            // an update in the key
            "a[i++] -= 2",
            "a[f()][0] **= 2",
            "a[f()] |= 1",
            "a[f()] >>>= 1",
            // logical assignment re-reads the target as well
            "a[f()] &&= 0",
            "a[f()] ||= 1",
            "g().p ??= 1",
        ] {
            let src = format!("{pre}{stmt}\n");
            assert_eq!(refused_at(&src), lines, "{stmt}");
        }
    }

    #[test]
    fn a_target_read_twice_without_effect_is_written() {
        for src in [
            "let x = 1\nx = x + 1\n",
            "let o = { p: 1 }\no.p = o.p + 1\n",
            "let a = [1, 2]\nlet k = 1\na[k] = a[k] ** 2\na[0] = a[0] << 1\n",
            "let a = [1, 2]\nfunction f() {\n  return 0\n}\na[f()]++\n--a[f()]\n",
        ] {
            assert_eq!(format(src).expect("fmt"), src);
        }
        // the compound forms print expanded; their targets are leaves
        for (src, out) in [
            ("let x = 1\nx += 1\n", "let x = 1\nx = x + 1\n"),
            (
                "let o = { p: 1 }\no.p += 1\n",
                "let o = { p: 1 }\no.p = o.p + 1\n",
            ),
        ] {
            assert_eq!(format(src).expect("fmt"), out);
        }
    }
}
