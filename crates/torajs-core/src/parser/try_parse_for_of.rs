//! `Parser::try_parse_for_of` extracted from `parser.rs` (chunk 163).
//!
//! Pre-extract this method was 421 LOC inside `impl Parser` block.
//! Body verbatim moves here as an `impl` block sibling.
//!
//! `try_parse_for_of` is the `for (let v of ...)` / `for await (let v
//! of ...)` parse path; it peek-lookaheads through the `for` + `(`
//! tokens to detect the of-of-form vs the C-style `for (init; cond;
//! step)`. Returns `Ok(None)` on non-for-of shape so `parse_stmt`
//! can fall through to `parse_for`. Body unchanged.
//!
//! 2026-07-03 fn-debt decomp: generator desugar + default ForOf
//! tail split into sub-fns below. RFC 20260727-dstr-decl-shape 刀 B:
//! decl-head patterns read via destr_shape's recursive PatShape
//! machine (forof_binding.rs); the flat forof_destr scanners are gone.

use super::*;

/// chunk B2/B3 — prepend the head-form prelude statements (the
/// fn-scoped `var k;` declaration and/or the for-in object hoist
/// `let __forin_obj_N = <src>;`) before the loop statement.
fn wrap_prelude(mut prelude: Vec<Stmt>, stmt: Stmt) -> Stmt {
    if prelude.is_empty() {
        stmt
    } else {
        prelude.push(stmt);
        Stmt::Block(prelude)
    }
}

impl<'a> Parser<'a> {
    /// chunk B2 (RFC 20260711 for-in) — head-form gate. Three forms:
    /// - `let` / `const`: block-scoped binding (`Some(false)`, false).
    /// - `var`: fn-scoped (`Some(true)`, false) — binds a fresh
    ///   loop-local and assigns the user's var-hoisted binding per
    ///   iteration.
    /// - bare `for (k in o)` / `for (k of a)` (`None`, true): assigns
    ///   an existing binding per iteration (no declaration). Gated on
    ///   IDENT immediately followed by contextual `of` / `in`, or on
    ///   a longer head that a depth-0 `of` / `in` closes before any
    ///   `;` (`for (x.y of …)`, `for ((x) in …)` — §14.7.5 takes a
    ///   LeftHandSideExpression there; `forof_binding` parses it), so
    ///   C-style inits and destructuring pattern heads fall through.
    ///
    /// Consumes the decl keyword on the decl forms. `None` = not a
    /// for-of/for-in head at all.
    fn scan_forof_head(&mut self) -> Option<(Option<bool>, bool, Option<bool>)> {
        // RFC 20260809 knife 3 — `for ([await] using x of …)` head;
        // see `forof_using.rs` for the shape test.
        if let Some(hint) = self.scan_forof_using_head() {
            return Some((Some(false), false, Some(hint)));
        }
        let is_var_decl = match self.peek() {
            // §14.7.5 — `for (let in obj)`: in sloppy code a `let`
            // followed by `in` is the IDENTIFIER as the head's
            // LeftHandSideExpression (test262 head-lhs-let), read by the
            // expression parser below; `let` before `of` keeps the
            // declaration reading the `[lookahead ≠ let]` restriction
            // gives it.
            Token::Let
                if self.let_reads_as_ident()
                    && matches!(
                        self.tokens.get(self.pos + 1).map(|t| &t.token),
                        Some(Token::Ident(n)) if n == "in"
                    ) =>
            {
                None
            }
            Token::Let | Token::Const => Some(false),
            Token::Var => Some(true),
            _ => None,
        };
        let bare_form = is_var_decl.is_none();
        if bare_form {
            // S2.24 刀 2 — `[` / `{` opens a bare assignment-pattern
            // head (`for ([a, b] of …)`); the caller scans + validates
            // it and restores on a non-of/in follow.
            if matches!(self.peek(), Token::LBracket | Token::LBrace) {
                return Some((None, true, None));
            }
            let next_is_of_in = matches!(
                self.tokens.get(self.pos + 1).map(|t| &t.token),
                Some(Token::Ident(n)) if n == "of" || n == "in"
            );
            let ident_head = matches!(self.peek(), Token::Ident(_)) && next_is_of_in;
            if !ident_head && !self.forof_expr_head_ahead() {
                return None;
            }
        } else {
            self.pos += 1;
        }
        Some((is_var_decl, bare_form, None))
    }

    /// chunk B2 — `var` head form: the fn-scoped declaration
    /// (`var k;`, Uninit init) prepended before the loop so var-hoist
    /// lifts it and the binding leaks past the loop per §14.7.5 /
    /// §14.3.2 var semantics.
    fn make_forof_var_decl(
        &mut self,
        is_var_decl: Option<bool>,
        assign_target: &Option<String>,
    ) -> Option<Stmt> {
        if is_var_decl != Some(true) {
            return None;
        }
        let target = assign_target.as_ref()?;
        let init = self.ast.add_expr(Expr::Uninit);
        Some(Stmt::LetDecl {
            mutable: true,
            name: target.clone(),
            type_ann: None,
            init,
            is_var: true,
        })
    }

    /// Annex B §B.3.5 — does an `=` at the cursor introduce a for-in
    /// head's initializer rather than a C-style `for`'s?
    ///
    /// The two spellings share a prefix (`for (var x = …`) and only
    /// diverge at the token after the initializer: `in` for §B.3.5,
    /// `;` for §14.7.4. Parsing speculatively and restoring would
    /// answer it, but every ordinary `for (var i = 0; …)` in the
    /// language would pay for a discarded expression parse and leave
    /// its nodes orphaned in the arena. A token scan is exact enough:
    /// the initializer is an AssignmentExpression, so a `;` or the
    /// head's own `)` at bracket depth zero ends the question before
    /// any `in` could belong to it.
    fn annexb_forin_init_ahead(&self) -> bool {
        let mut depth = 0i32;
        let mut k = self.pos + 1;
        while let Some(t) = self.tokens.get(k) {
            match &t.token {
                Token::LParen | Token::LBracket | Token::LBrace => depth += 1,
                Token::RParen | Token::RBracket | Token::RBrace => {
                    if depth == 0 {
                        return false;
                    }
                    depth -= 1;
                }
                Token::Semi if depth == 0 => return false,
                Token::Ident(n) if depth == 0 && n == "in" => return true,
                _ => {}
            }
            k += 1;
        }
        false
    }

    /// Read §B.3.5's `Initializer` and judge the two halves of
    /// §11.2.2 the parser can see. Answers the assignment statement
    /// the loop prelude runs before its first iteration — the
    /// initializer is evaluated once, in the head, and the first key
    /// then overwrites the binding.
    fn parse_annexb_forin_init(&mut self, name: &str) -> Result<Stmt, String> {
        let at = self.at();
        self.pos += 1; // consume `=`
        // `Initializer[~In]`: the `in` that follows belongs to the
        // for-in head, not to the expression.
        let saved_no_in = std::mem::replace(&mut self.in_for_init, true);
        let value = self.parse_assign();
        self.in_for_init = saved_no_in;
        let value = value?;
        if self.strict_here() {
            return Err(format!(
                "a for-in head may not initialize its binding in strict code                  at {at} (ES annexB §B.3.5)"
            ));
        }
        self.ast.annexb_forin_init_positions.push(at);
        let target = self.ast.add_expr(Expr::Ident(name.to_string()));
        let assign = self.ast.add_expr(Expr::Assign { target, value });
        Ok(Stmt::Expr(assign))
    }

    /// chunk B2 — assignment-form body wrap: `{ k = __forvar_N; body }`
    /// so the user's binding tracks the fresh loop-local each
    /// iteration (`var` and bare head forms).
    pub(super) fn wrap_assign_form(&mut self, target: &str, fresh: &str, body: Stmt) -> Stmt {
        let target_ref = self.ast.add_expr(Expr::Ident(target.to_string()));
        let fresh_ref = self.ast.add_expr(Expr::Ident(fresh.to_string()));
        let assign = self.ast.add_expr(Expr::Assign {
            target: target_ref,
            value: fresh_ref,
        });
        Stmt::Block(vec![Stmt::Expr(assign), body])
    }

    /// P-iter — the `(parent, sep)` of a `for (… of <expr>.split(<lit>))`
    /// loop that lowers as `Stmt::ForOfSplitIter`: a SplitIter over the
    /// parent with a per-iteration Substr borrow, no Array<Substr>.
    ///
    /// The separator must be a string literal, so the iter's borrow of
    /// it is a STATIC global that outlives the loop. The loop variable
    /// is a read-only borrow there, so a `let` head the body (or a
    /// closure in it) writes takes the array lane instead: its variable
    /// is an ordinary mutable binding. A `const` head's writes throw.
    fn split_iter_source(
        &self,
        kind: &str,
        src: ExprId,
        head_is_const: bool,
        var_name: &str,
        body: &Stmt,
    ) -> Option<(ExprId, ExprId)> {
        let Expr::Call { callee, args } = self.ast.get_expr(src) else {
            return None;
        };
        let Expr::Member { obj, name } = self.ast.get_expr(*callee) else {
            return None;
        };
        let lit_sep = args.len() == 1 && matches!(self.ast.get_expr(args[0]), Expr::String(_));
        if kind != "of" || name != "split" || !lit_sep {
            return None;
        }
        let written = !head_is_const
            && crate::ssa_lower_closure_captures::collect_assigned_names_scoped(
                &self.ast,
                std::iter::once(body),
                &[],
            )
            .contains(var_name);
        (!written).then_some((*obj, args[0]))
    }

    pub(super) fn try_parse_for_of(&mut self, is_async: bool) -> Result<Option<Stmt>, String> {
        let saved = self.pos;
        // §14.7.5.7 — a `const` head's per-iteration binding is
        // immutable; a write to it in the body throws (rotation 636,
        // `throw_on_const_loop_var_writes`).
        let head_is_const = matches!(self.peek(), Token::Const);
        let Some((is_var_decl, bare_form, is_using)) = self.scan_forof_head() else {
            return Ok(None);
        };
        self.reject_forof_using_misuse(is_using, None)?;
        // S2.24 刀 2 — bare assignment-pattern head: a fresh loop
        // local receives each element; the body prepends the same
        // pattern-assignment expansion the statement form uses.
        let mut destruct_assign: Option<ExprId> = None;
        let (destruct_pat, var_name, assign_target, lhs_expr) = if bare_form
            && matches!(self.peek(), Token::LBracket | Token::LBrace)
        {
            let Some((head, pattern)) = self.parse_bare_bracket_head() else {
                self.pos = saved;
                return Ok(None);
            };
            destruct_assign = pattern;
            head
        } else {
            let Some(head) = self.parse_forof_binding_and_pattern(saved, is_var_decl, bare_form)
            else {
                return Ok(None);
            };
            head
        };
        // P5.3 — preserve the optional `: T` annotation on the
        // binding name so check.rs / ssa_lower can pin the var's
        // type when src's element type is harder to infer (Type::Any
        // sources or user iterables).
        let var_type_ann: Option<String> = if matches!(self.peek(), Token::Colon) {
            self.pos += 1;
            Some(self.parse_type_ann()?)
        } else {
            None
        };
        let have_type_ann = var_type_ann.is_some();
        self.judge_forof_head_binding(is_var_decl, &var_name, assign_target.as_deref())?;
        // annexB §B.3.5 — `for (var x = 5 in o)`. Only the `var` form
        // with a plain BindingIdentifier takes it: a `let` / `const`
        // head, a destructuring one, and the `of` spelling all have
        // no such production and fall through to the restore below,
        // which is the SyntaxError every engine answers for them.
        // The name to write is the USER's binding, which for a `var`
        // head lives in `assign_target` — `var_name` by then is the
        // fresh per-iteration local the loop overwrites.
        let annexb_init = if is_var_decl == Some(true)
            && destruct_pat.is_none()
            && matches!(self.peek(), Token::Eq)
            && self.annexb_forin_init_ahead()
        {
            let bound = assign_target.clone().unwrap_or_else(|| var_name.clone());
            Some(self.parse_annexb_forin_init(&bound)?)
        } else {
            None
        };
        // Contextual `of` / `in` keyword — must be an Ident. Anything
        // else (`=` for a regular let-in-init, `;` for empty init, etc.)
        // means this is NOT a for-of/in and we restore.
        let kind = match self.peek() {
            Token::Ident(_) if self.at_word("of") => Some("of"),
            Token::Ident(n) if n == "in" => Some("in"),
            _ => None,
        };
        let Some(kind) = kind else {
            self.pos = saved;
            return Ok(None);
        };
        self.pos += 1; // consume "of" / "in"
        self.reject_forof_using_misuse(is_using, Some(kind))?;
        let _ = have_type_ann; // not yet propagated; suppress unused warning
        let raw_src = self.parse_forof_source(kind)?;
        self.mark_forof_head_tdz(is_var_decl, &destruct_pat, &var_name, raw_src);
        let (src, forin_obj, forin_obj_hoist) = if kind == "in" {
            let (s, o, h) = self.make_forin_src(raw_src);
            (s, Some(o), Some(h))
        } else {
            (raw_src, None, None)
        };
        match self.peek() {
            Token::RParen => self.pos += 1,
            t => {
                return Err(format!(
                    "expected `)` after for-of source, got {t:?} at {}",
                    self.at()
                ));
            }
        }
        let body_start = self.pos;
        let body = self.parse_single_stmt_body()?;
        // §14.7.5 ForIn/OfStatement takes a Statement, not a
        // Declaration — same gate every other single-stmt body has
        // (r294 刀 4; test262 for-of/decl-cls family).
        self.reject_decl_in_single_stmt(
            &body,
            body_start,
            if kind == "in" {
                "a for-in loop"
            } else {
                "a for-of loop"
            },
            super::single_stmt_judge::SingleStmtPos::LoopBody,
        )?;
        // RFC 20260809 knife 3 — the body opens with a per-iteration
        // UsingDecl over a fresh loop local; see `forof_using.rs`.
        let (var_name, body) = if let Some(hint_await) = is_using {
            self.wrap_forof_using_body(var_name, body, hint_await)
        } else {
            (var_name, body)
        };
        // RFC 20260727-dstr-decl-shape 刀 B — prepend the recursive
        // pattern binds when the loop var was a decl-head pattern.
        let body =
            self.wrap_forof_pattern_body(&destruct_pat, &var_name, body, is_var_decl == Some(true));
        let body = if head_is_const && destruct_pat.is_none() && assign_target.is_none() {
            self.throw_on_const_loop_var_writes(&var_name, body)
        } else {
            body
        };
        // chunk B2 / S2.24 — the head's write-back, whichever shape
        // the head took (`forof_binding::wrap_forof_head_writes`).
        let body = self.wrap_forof_head_writes(
            &assign_target,
            lhs_expr,
            destruct_assign,
            &var_name,
            body,
        )?;
        let var_decl = self.make_forof_var_decl(is_var_decl, &assign_target);
        // Prelude order: the fn-scoped `var k;` first, then the
        // for-in object hoist (its init may reference `k`-free exprs
        // only, but keeping decl-before-init order is the safe form).
        let prelude: Vec<Stmt> = var_decl
            .into_iter()
            .chain(annexb_init)
            .chain(forin_obj_hoist)
            .collect();

        if let Some((parent, sep)) =
            self.split_iter_source(kind, src, head_is_const, &var_name, &body)
        {
            let split = Stmt::ForOfSplitIter {
                var_name,
                parent,
                sep,
                body: Box::new(body),
            };
            return Ok(Some(wrap_prelude(prelude, split)));
        }

        // Rotation 552 (551-06) — a call to a known generator factory
        // (`for (const v of gen())`) takes the default lane below like
        // every other source. The parse-time I.2 desugar that stood
        // here (`let __it = gen(); while (true) { let __step =
        // __it.next(); if (__step.done) break; … }`) predates typed
        // for-of over a class iterator and had no IteratorClose: a
        // `break` / `return` / throw out of the loop never ran the
        // generator's `return()`, so its `finally` never ran — while
        // the same loop over `const it = gen()` (an Ident source, the
        // iter_protocol lane) closed correctly. The desugar's own
        // comment recorded the Ident case as its limitation; the lane
        // it deferred to now handles both, with §7.4.9 on every exit
        // (RFC 20260901-scope-exit-drops 刀 2).

        // P5.3 — default for-of emits Stmt::ForOf wrapped in a
        // Stmt::Block that hoists src to a fresh Ident binding (or
        // reuses the source Ident). ssa_lower dispatches on the
        // bound src's check-time type to pick array-walk vs iterator-
        // protocol. The pre-allocated `elem_expr = src_ident[i_ident]`
        // routes element loads through Expr::Index lowering — handles
        // Type::Any / Substr / typed-Array uniformly.
        let default_stmt =
            self.emit_forof_default(var_name, var_type_ann, src, body, is_async, forin_obj);
        Ok(Some(wrap_prelude(prelude, default_stmt)))
    }

    /// Default for-of tail (P5.3 `Stmt::ForOf` emission; `for await`
    /// is carried by the `is_await` flag alone) — split from
    /// `try_parse_for_of` (2026-07-03, fn-debt decomp). Body verbatim;
    /// the two `Ok(Some(..))` tails become plain `Stmt`s.
    pub(super) fn emit_forof_default(
        &mut self,
        var_name: String,
        var_type_ann: Option<String>,
        src: ExprId,
        body: Stmt,
        is_async: bool,
        forin_obj: Option<ExprId>,
    ) -> Stmt {
        let id = self.mint_desugar_id();
        let i_name = format!("__forof_i_{id}");
        // src reuse rule: if src is already an Ident, no temp needed —
        // its binding stays the owner. Else hoist into a fresh
        // `__forof_src_<id>` let so the body's repeated reads see a
        // stable name (and ssa_lower can look up its type).
        let src_is_ident = matches!(self.ast.get_expr(src), Expr::Ident(_));
        let src_ident_name = if src_is_ident {
            if let Expr::Ident(n) = self.ast.get_expr(src) {
                n.clone()
            } else {
                unreachable!()
            }
        } else {
            format!("__forof_src_{id}")
        };
        // Pre-allocate elem_expr = src_ident[i_ident]. Hole Z — the
        // for-await element await is NOT desugared to a `.value`
        // Member here: the parser has no types, and `.value` conflates
        // the await unwrap with a real user member (a Struct element
        // without a `value` field died on member lookup). The
        // `is_await` flag on Stmt::ForOf carries the async form;
        // check_stmt_for_of unwraps Promise(T) → T by type and
        // ssa_lower_stmt_for_of awaits Promise-typed elements (the
        // frame suspends until each settles, then reads its value) —
        // every non-thenable element awaits to itself per §27.2.
        let src_ref_for_index = self.ast.add_expr(Expr::Ident(src_ident_name.clone()));
        let i_ref_for_index = self.ast.add_expr(Expr::Ident(i_name.clone()));
        let elem_expr = self.ast.add_expr(Expr::Index {
            obj: src_ref_for_index,
            index: i_ref_for_index,
        });
        let forof_stmt = Stmt::ForOf {
            var_name,
            var_type_ann,
            src_ident: src_ident_name,
            i_ident: i_name,
            elem_expr,
            body: Box::new(body),
            forin_obj,
            is_await: is_async,
        };
        if src_is_ident {
            forof_stmt
        } else {
            // Hoist src into a fresh let, then ForOf reads it by name.
            let let_src = Stmt::LetDecl {
                mutable: false,
                name: format!("__forof_src_{id}"),
                type_ann: None,
                init: src,
                is_var: false,
            };
            Stmt::Block(vec![let_src, forof_stmt])
        }
    }
}
