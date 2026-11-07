//! The MethodDefinition half of a class generator method — split
//! from `parse_class_decl_generator.rs` when the parser reached the
//! 500-line limit. The sibling decides WHICH member name is being
//! defined; everything from the parameter list to the synthesized
//! `function*` and its ordinary forwarder happens here. See that
//! file's module docs for why the receiver rides in as a parameter
//! and why the body's `this` mints `__genrecv`.

use super::Parser;
use crate::ast::desugar_objlit_super::{GEN_HOME_MARKER, GEN_HOME_PARAM, gen_method_super};
use crate::ast::{
    ClassMethod, Expr, GEN_ARGV_PARAM, GEN_METHOD_PREFIX, GEN_RECV_PARAM, Param, PropKey, Stmt,
    Visibility,
};
use crate::lexer::Token;

impl<'a> Parser<'a> {
    /// The MethodDefinition body: the caller has consumed `*` and
    /// the member name, and everything from the parameter list to the
    /// synthesized `function*` plus its forwarder happens here.
    /// `computed_name` says whether that name came out of a
    /// `[...]` key, which changes exactly one thing below.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn finish_class_generator_method(
        &mut self,
        class_name: &str,
        parent: Option<&str>,
        is_static: bool,
        is_async: bool,
        visibility: Visibility,
        member_span_start: u32,
        member_name: String,
        computed_name: bool,
        methods: &mut Vec<ClassMethod>,
        static_methods: &mut Vec<ClassMethod>,
    ) -> Result<(), String> {
        // §15.7.1 ClassElementName — a generator is always a
        // SpecialMethod, so `*constructor(){}` dies here while the
        // plain one in the sibling parser IS the constructor. A
        // private name arrived mangled and cannot collide. A COMPUTED
        // one is exempt for the reason the ordinary member path
        // exempts it: its key is not known until the class definition
        // evaluates, so no static spelling of it can be an early
        // error.
        if !computed_name {
            self.reject_class_element_name(
                class_name,
                &member_name,
                is_static,
                true,
                super::class_element_name::ClassElementPos::Method { special: true },
            )?;
        }

        // §15.5.1 — the generator bit swaps in BEFORE the param list
        // (FormalParameters[+Yield]); error paths do not restore.
        let saved_gen = std::mem::replace(&mut self.in_generator, true);
        let (mut params, destr_lets) =
            self.with_async_params(is_async, |p| p.parse_param_list())?;
        self.infer_default_param_anns(&mut params);
        // A method definition takes UniqueFormalParameters (§15.4).
        self.finish_formal_params(&params, &destr_lets, true)?;

        let return_type = if matches!(self.peek(), Token::Colon) {
            self.pos += 1;
            let ann = self.parse_type_ann()?;
            Some(super::type_ann_helpers::unwrap_generator_return_ann(&ann))
        } else {
            None
        };

        match self.peek() {
            Token::LBrace => self.pos += 1,
            t => {
                return Err(format!(
                    "expected `{{` after generator method `{member_name}` header in class `{class_name}`, got {t:?} at {}",
                    self.at()
                ));
            }
        }
        // The body's `this` mints `Ident(GEN_RECV_PARAM)` from here — see
        // the module docs for why it cannot wait for `desugar_classes`.
        // Every expression the body mints lands in the arena from here
        // on, so remembering the high-water mark gives an exact range to
        // sweep for `super` afterwards without walking statements.
        let body_expr_start = self.ast.exprs.len();
        let saved_in_gen = self.in_gen_class_method;
        self.in_gen_class_method = true;
        // S2.9 — a generator method is a method: `super()` in it is an
        // early SyntaxError (ES §15.7.1). `super.m()` stays legal and is
        // resolved below.
        let saved_super = std::mem::replace(&mut self.super_call_allowed, false);
        let saved_async_gen = std::mem::replace(&mut self.in_async_gen, is_async);
        let saved_await = std::mem::replace(&mut self.await_allowed, is_async);
        let saved_await_res = std::mem::replace(&mut self.await_reserved, is_async);
        let strict_outer = self.in_strict_fn;
        let mut body = Vec::new();
        while !matches!(self.peek(), Token::RBrace | Token::Eof) {
            match self.parse_stmt() {
                Ok(s) => {
                    self.arm_strict_directive(&s, &body);
                    body.push(s);
                }
                Err(e) => {
                    self.in_gen_class_method = saved_in_gen;
                    self.in_generator = saved_gen;
                    self.in_async_gen = saved_async_gen;
                    self.await_allowed = saved_await;
                    self.await_reserved = saved_await_res;
                    return Err(e);
                }
            }
        }
        self.in_gen_class_method = saved_in_gen;
        self.in_generator = saved_gen;
        self.in_async_gen = saved_async_gen;
        self.await_allowed = saved_await;
        self.await_reserved = saved_await_res;
        self.super_call_allowed = saved_super;
        // Byte end of the MethodDefinition span (ES §20.2.3.5) — the
        // closing `}`, captured before it is consumed, same as the
        // ordinary method path.
        let member_span_end = self.tokens.get(self.pos).map(|t| t.span.end).unwrap_or(0);
        match self.peek() {
            Token::RBrace => self.pos += 1,
            t => {
                return Err(format!(
                    "expected `}}` to end generator method `{member_name}` body in class `{class_name}`, got {t:?} at {}",
                    self.at()
                ));
            }
        }
        let span = crate::lexer::Span {
            start: member_span_start,
            end: member_span_end,
        };
        // A destructured parameter (`*g({a, b}) {}`) becomes a synthetic
        // `__param_destr_N` param plus a prefix of `let` statements that
        // unpack it. `desugar_generators` peels exactly those into the
        // `__Gen_*` constructor — ES §9.2 binds parameters eagerly, so a
        // throwing destructure fires at the call, not at the first
        // `next()` — and it learns the count from this table. The count is
        // of body statements, so the receiver parameter prepended below
        // does not enter into it.
        self.reject_lexical_shadowing_param(&params, &destr_lets, &body)?;
        self.reject_use_strict_with_non_simple_params(&params, &body)?;
        // §11.2.2 — a class body is strict code whatever the goal, so
        // this body needs the directive written in like every other
        // method's (`finish_fn_body_strict`); rotation 632's generator
        // knife then carries it onto the `next()` the state machine
        // becomes, which is where the per-function probe reads it.
        // `destr_prefix` below counts the lets that follow the
        // directive, which is where `desugar_generators` peels them.
        self.finish_fn_body_strict(strict_outer, &params, &mut body)?;
        let destr_prefix = destr_lets.len();
        let body = self.prepend_param_lets(destr_lets, body);

        // a static body's `super.m()` names the parent class object, not
        // a `__cm_` method; the kernel below reads it off the home
        if !is_static {
            Self::rewrite_supercalls_in_range(&mut self.ast, body_expr_start, parent);
        }
        let takes_home = gen_method_super(&mut self.ast, (&params, &body), (class_name, is_static));

        // RFC 20260729-fn-value-any V2a — whether the body observes
        // its receiver at all. Every `this` minted
        // `Ident(GEN_RECV_PARAM)` during the body parse, and the
        // super rewrite above minted the same name for its receiver
        // argument, so one arena sweep over the body's expr range
        // answers both. A receiver-free body lets the forwarder pass
        // `undefined` instead of `this`, which makes the forwarder
        // itself this-free: the S2.38 metadata pass stamps
        // FLAG_CLASS_METHOD_THIS_FREE and a detached
        // `C.prototype.g` bare call (`let ref = C.prototype.m;
        // ref(5)`, the t262 dflt-params template family's shape)
        // runs instead of the receiver TypeError.
        // Static methods are excluded (the `|| is_static` below):
        // rotation 243's sweep caught 85 `async-gen-meth-static-*`
        // regressions — a static forwarder that stops mentioning
        // `this` breaks the `__sm_<C>__<m>` static-member alias
        // chain (`let m = C.method` lowers to an unknown
        // `__sm_…` ident / a whole-program generic-arity reject),
        // so the static value-use face keeps its `this`-passing
        // forwarder until that chain gets its own lane.
        let body_reads_recv = is_static
            || self.ast.exprs[body_expr_start..]
                .iter()
                .any(|e| matches!(e, Expr::Ident(n) if n == GEN_RECV_PARAM));

        // RFC 20260801-arguments-method-face knife 2b — shared with
        // the object-literal generator shorthand's knife 4d.
        let body_uses_arguments =
            self.rename_gen_arguments_to_argv(&body, &params, body_expr_start);

        // The hoisted generator: receiver first, then the user's params.
        // An instance receiver carries the declaring class's own name
        // (S2.11): `super.m()` rewrites below to `__cm_<Parent>__<m>`,
        // whose first parameter is the parent's nominal type, and `any`
        // is not admitted into a heap-typed parameter slot. Naming the
        // declaring class rather than the parent is what makes the
        // inherited direction work too — the receiver slot admits a
        // subclass by prefix layout, so a grandchild instance reaching a
        // generator declared two levels up still type-checks.
        //
        // `static *g()` keeps `any`: there the receiver is the class
        // object rather than an instance, and no nominal type describes
        // it.
        let synth_name = format!("{GEN_METHOD_PREFIX}{class_name}__{member_name}");
        if destr_prefix > 0 {
            self.ast
                .gen_param_destr_prefix
                .insert(synth_name.clone(), destr_prefix);
        }
        // A receiver-free body (V2a) relaxes the instance receiver's
        // nominal ann to `any`: nothing reads the slot, and the
        // forwarder passes `undefined`, which a nominal-typed param
        // would refuse at check time. The nominal ann stays for
        // bodies that DO read it — `super.m()`'s rewrite depends on
        // it (S2.11), and those minted the name so they keep `this`.
        let mut synth_params = vec![Param {
            name: GEN_RECV_PARAM.into(),
            type_ann: Some(if is_static || !body_reads_recv {
                "any".into()
            } else {
                class_name.to_string()
            }),
            default: None,
            is_rest: false,
        }];
        // the body's `super` sites read the home object off this slot
        // (`GEN_HOME_PARAM`); the forwarder fills it
        if takes_home {
            synth_params.push(Param {
                name: GEN_HOME_PARAM.into(),
                type_ann: Some("any".into()),
                default: None,
                is_rest: false,
            });
        }
        synth_params.extend(params.iter().cloned());
        // Knife 2b — the argv rides a trailing `any` param: an
        // ordinary generator param, so the __Gen field / ctor /
        // factory plumbing carries it with zero desugar changes.
        if body_uses_arguments {
            synth_params.push(Param {
                name: GEN_ARGV_PARAM.into(),
                type_ann: Some("any".into()),
                default: None,
                is_rest: false,
            });
        }
        // P-SURF S2.18 — `async *g() {}`. Async-ness rides a side table
        // keyed by the declared name, so the hoisted `function*` is
        // registered exactly as a top-level `async function*` would be.
        // The set is `async_generator_fns` rather than `async_fns`
        // because §27.6 says the factory hands back the generator object
        // directly; Promise-wrapping it is `desugar_async`'s job for
        // ordinary async functions only, and the step methods get their
        // Promise shape later via `desugar_generators`.
        //
        // The forwarder below stays an ordinary method for the same
        // reason: it returns that object unchanged.
        if is_async {
            self.ast.async_generator_fns.insert(synth_name.clone());
        }
        self.synth_classes.push(Stmt::FnDecl {
            name: synth_name.clone(),
            type_params: Vec::new(),
            params: synth_params,
            return_type,
            body,
            is_generator: true,
            span,
        });

        // The forwarder: `return __cm_gen_C__g(this, ...params)` —
        // or `undefined` in place of `this` for a receiver-free body
        // (V2a), which is what lets the metadata pass prove the
        // forwarder this-free.
        let callee = self.ast.add_expr(Expr::Ident(synth_name));
        let recv_arg = if body_reads_recv {
            let this_eid = self.ast.add_expr(Expr::This);
            // A static forwarder's receiver is the constructor object
            // (ES §15.7.14), spelled the way a user-written `this` in
            // a static body is (`primary.rs`): registered as a static
            // this site so pass 2 mints the class name, not `__this`.
            // Unregistered, pass 2 gave the forwarder a promoted
            // `__this: any` head: `this === C` inside the generator
            // answered false, and the head kept the forwarder off the
            // head-less argv face — every spread call site of a static
            // generator method died at the callee boxing, and a value
            // escape (`var ref = C.method`) killed the static face so
            // `arguments.length` answered 0 (rotation 626).
            if is_static {
                self.ast
                    .static_this_sites
                    .insert(this_eid, class_name.to_string());
            }
            this_eid
        } else {
            self.ast.add_expr(Expr::Ident("undefined".into()))
        };
        let mut args = vec![recv_arg];
        if takes_home {
            args.push(self.ast.add_expr(Expr::Ident(GEN_HOME_MARKER.into())));
        }
        for p in &params {
            args.push(self.ast.add_expr(Expr::Ident(p.name.clone())));
        }
        // Knife 2b — the forwarder hands over its own argv as
        // `[...arguments]`: the inline-spread rewrite expands the
        // exact call-site args when the forwarder joins the method
        // static-argv face, and degrades to the declared params
        // otherwise (never a compile break).
        if body_uses_arguments {
            let src = self.ast.add_expr(Expr::Ident("arguments".into()));
            let spread = self.ast.add_expr(Expr::Spread { expr: src });
            args.push(self.ast.add_expr(Expr::Array(vec![spread])));
        }
        let call = self.ast.add_expr(Expr::Call { callee, args });
        let forwarder = ClassMethod {
            name: PropKey::from(member_name),
            type_params: Vec::new(),
            params,
            // NOT `return_type` — that is the unwrapped YIELD type,
            // which is what the hoisted `function*` above wants (the
            // desugar builds the iterator class from T and rewrites
            // the decl to answer that class). The forwarder answers
            // the generator OBJECT, so carrying T here declared
            // `*g(): Generator<number>` to return a number while its
            // body returned the class — a type error on every
            // annotated generator method, sync and async alike.
            // Leaving it open lets the body's own verdict stand, the
            // same way an unannotated one already worked.
            return_type: None,
            body: vec![Stmt::Return(Some(call))],
            is_abstract: false,
            visibility,
            accessor_kind: None,
            span,
        };
        if is_static {
            static_methods.push(forwarder);
        } else {
            methods.push(forwarder);
        }
        Ok(())
    }

    /// Resolve `super.m(args)` markers minted inside a hoisted generator
    /// body. `from` is the arena high-water mark taken before the body
    /// was parsed, so the range covers exactly that body's expressions.
    ///
    /// This has to run in the parser rather than in `desugar_classes`,
    /// which normally owns the rewrite: by the time that pass runs,
    /// `desugar_generators` has already moved the body again — into the
    /// `__Gen_*` state machine — and it is no longer reachable as a
    /// method body of any class.
    ///
    /// The receiver is the synthesized parameter rather than `this`, for
    /// the same reason the body's `this` was: `this` inside the state
    /// machine denotes the `__Gen_*` instance.
    ///
    /// With no parent the markers are left alone, so the existing "no
    /// parent class" diagnostic still fires.
    ///
    /// The receiver's type is what made the call type-check: it is the
    /// declaring class's own name rather than `any`, so it meets
    /// `__cm_<Parent>__<m>`'s nominal first parameter (S2.11 — see the
    /// receiver-parameter comment above for why the declaring class and
    /// not the parent).
    ///
    /// **Known gap.** Only the *direct* parent is consulted, so
    /// `class C extends B extends A` reaching A's `m` rewrites to
    /// `__cm_B__m` and fails as an unknown identifier. That is not a
    /// generator defect — `desugar_classes_super` resolves ordinary
    /// methods the same way and the plain-method spelling fails
    /// identically (measured). Walking the chain fixes both at once.
    fn rewrite_supercalls_in_range(ast: &mut crate::ast::Ast, from: usize, parent: Option<&str>) {
        let Some(parent_name) = parent else {
            return;
        };
        for i in from..ast.exprs.len() {
            let (m_name, args) = match &ast.exprs[i] {
                Expr::Call { callee, args } => match &ast.exprs[callee.0 as usize] {
                    Expr::Ident(n) => match n.strip_prefix("__supercall__") {
                        Some(m) => (m.to_string(), args.clone()),
                        None => continue,
                    },
                    _ => continue,
                },
                _ => continue,
            };
            let callee = ast.add_expr(Expr::Ident(format!("__cm_{parent_name}__{m_name}")));
            let recv = ast.add_expr(Expr::Ident(GEN_RECV_PARAM.into()));
            let mut new_args = Vec::with_capacity(args.len() + 1);
            new_args.push(recv);
            new_args.extend(args);
            ast.exprs[i] = Expr::Call {
                callee,
                args: new_args,
            };
        }
    }
}
