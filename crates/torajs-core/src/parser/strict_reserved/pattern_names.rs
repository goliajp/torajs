//! The name a binding position in a destructuring pattern reads: an
//! ordinary identifier, or a contextual or reserved word the position
//! admits as one.

use crate::parser::reserved_ident::is_ident_spelled_reserved;
use crate::parser::*;

impl Parser<'_> {
    /// The spelling a token binds under in a destructuring SHORTHAND
    /// position (`var { x } = o`), or `None` when the position needs
    /// the explicit `field: binding` rename.
    ///
    /// Four words arrive here that are not `Token::Ident`. `async` and
    /// `type` are unconditional — nobody reserves them. The other two
    /// each carry the judgement that governs that word and nothing
    /// else, which is why they are not folded into
    /// [`Parser::contextual_binding_name`]:
    ///
    /// - `yield` — reserved inside a generator, which spells a
    ///   YieldExpression instead, and in strict code (§12.7.2).
    ///   Sloppy non-generator code binds it, in every shorthand
    ///   position measured: a parameter pattern, a catch parameter, an
    ///   arrow's parameter, and `for (let { yield } of …)` — §14.3.1.1
    ///   restricts `let` in the BoundNames of a lexical declaration,
    ///   and says nothing about `yield`.
    /// - `await` — reserved by the grammar's `[Await]` parameter alone
    ///   (§15.8.1). The Module-goal half of the question is stamped
    ///   after the parse, so an admitted site is RECORDED for
    ///   `triage_await_idents` rather than answered here. That
    ///   recording is the whole reason this takes `&mut self`.
    ///
    /// - `let` — §12.7.2 like `yield`, PLUS §14.3.1.1, which refuses it
    ///   in the BoundNames of a lexical declaration in sloppy code too.
    ///   That second half is `pattern_binds_lexically`, and the axis it
    ///   draws is lexical-vs-var, NOT var-vs-everything. Measured
    ///   against node in a sloppy script, eleven cells, tr matching all
    ///   eleven: `var { let }`, a function parameter, an arrow
    ///   parameter, `for (var { let } of …)`, a nested pattern inside
    ///   any of them, and the `{ let: x }` rename all bind;
    ///   `let { let }`, `const { let }`, `for (let { let } of …)`,
    ///   `"use strict"` and — the cell that settles the axis —
    ///   **`catch ({ let })`** all reject, while `catch ({ yield })`
    ///   binds.
    pub(in crate::parser) fn shorthand_binding_name(&mut self) -> Option<&'static str> {
        match self.peek() {
            // `let` needs the binding form as well as the strictness:
            // §14.3.1.1 refuses it in the BoundNames of a lexical
            // declaration even in sloppy code.
            t if Self::reserved_word_of(t) == Some("let")
                && self.let_reads_as_ident()
                && !self.pattern_binds_lexically =>
            {
                // Admitted sites park for the goal gate, same as every
                // other `let` / `yield` admission: `let_reads_as_ident`
                // and `yield_reads_as_ident` answer the PER-FUNCTION
                // half of §12.7.2, and only `ast.program_is_sloppy()`
                // — stamped after the parse — answers the goal half.
                // Without the record, `var { let } = {}` and every
                // pattern slot beside it bound in a MODULE, where node
                // reports "Unexpected strict mode reserved word".
                self.record_strict_goal_site("let");
                Some("let")
            }
            t if self.yield_names_here(t) => {
                let at = self.at();
                self.ast.yield_ident_positions.push(at);
                Some("yield")
            }
            t if self.await_names_here(t) => {
                self.admit_await_ident();
                Some("await")
            }
            // Re-peeked rather than bound: an arm above needs `&mut
            // self`, so no arm may hold a reference from the scrutinee.
            _ => Self::contextual_binding_name(self.peek()),
        }
    }

    /// The name a BINDING POSITION reads here: an ordinary
    /// `Ident`, or a contextual keyword this position admits as one.
    /// Peek only — the caller advances.
    ///
    /// Every slot in a destructuring pattern is such a position, and
    /// they used to disagree: the object half asked
    /// [`Self::shorthand_binding_name`] at its shorthand slot while
    /// the array elements, both rest slots and the rename targets
    /// matched `Token::Ident` alone, so `var { let }` bound and
    /// `var [ let ]`, `var { ...let }` and `var { a: let }` were
    /// SyntaxErrors that node runs. One spelling, asked everywhere.
    pub(in crate::parser) fn pattern_binding_name(&mut self) -> Option<String> {
        if let Token::Ident(n) = self.peek() {
            if is_ident_spelled_reserved(n) {
                return None;
            }
            let n = n.clone();
            self.ast.note_bound_name(&n);
            return Some(n);
        }
        self.shorthand_binding_name().map(|s| s.to_string())
    }

    /// Run `f` with `pattern_binds_lexically` cleared — for a
    /// position that NAMES something without lexically declaring it.
    /// §14.3.1.1 restricts `let` in the BoundNames of a `let` /
    /// `const` declaration and says nothing about anywhere else, so a
    /// label, a `var` binding, a formal parameter and a catch
    /// parameter all admit the word that `let { let }` refuses.
    pub(in crate::parser) fn in_non_lexical_position<T>(
        &mut self,
        f: impl FnOnce(&mut Self) -> T,
    ) -> T {
        let saved = std::mem::replace(&mut self.pattern_binds_lexically, false);
        let r = f(self);
        self.pattern_binds_lexically = saved;
        r
    }
}
