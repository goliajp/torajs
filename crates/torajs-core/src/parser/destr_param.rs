//! A destructuring pattern in a parameter list.

use super::*;

impl<'a> Parser<'a> {
    /// Parse the pattern into `let` bindings off a synthesized param
    /// and return that param's name.
    ///
    /// The bound names are judged as BindingIdentifiers here, where they
    /// are read: §13.1.1 refuses `eval` / `arguments` and §12.7.2 the
    /// strict reserved words (escaped spellings included) in strict
    /// code. A function with a non-simple parameter list cannot carry
    /// its own "use strict" (§15.2.1), so the strictness these names
    /// answer to is already known at this point.
    pub(super) fn parse_destr_param(&mut self, lets: &mut Vec<Stmt>) -> Result<String, String> {
        let synth = format!("__param_destr_{}", self.mint_desugar_id());
        let from = lets.len();
        self.parse_destr_into(synth.clone(), lets)?;
        let strict = self.strict_here();
        for s in &lets[from..] {
            if let Stmt::LetDecl { init, .. } = s {
                self.ast.param_destr_inits.insert(*init);
            }
            if let Stmt::LetDecl { name, .. } = s
                && !name.starts_with("__")
            {
                self.note_strict_binding(name, strict)?;
            }
        }
        Ok(synth)
    }

    /// `body` with a destructuring parameter list's `let`s in front of
    /// it, but behind its directive prologue: a body strict by
    /// inheritance carries a written-in directive that has to stay the
    /// head for the per-function strictness probe to read it.
    /// `desugar_generators` peels a generator's lets off the same spot.
    pub(super) fn prepend_param_lets(&self, lets: Vec<Stmt>, mut body: Vec<Stmt>) -> Vec<Stmt> {
        let at = crate::ast::sloppy_this_prologue::directive_prologue_len(&body, &self.ast.exprs);
        body.splice(at..at, lets);
        body
    }

    /// §13.1.1 / §12.7.2 for the parameter of `x => body`, judged once
    /// the body is read: a block body's own "use strict" makes the
    /// parameter strict too (§15.3.1).
    pub(super) fn judge_bare_arrow_param(
        &mut self,
        name: &str,
        body: &[Stmt],
    ) -> Result<(), String> {
        let own = self.prologue_says_use_strict(body);
        let strict = self.strict_here() || own;
        self.note_strict_binding(name, strict)
    }
}
