//! `Checker::type_of` expression-typing cluster (chunk 427).
//!
//! Extracted verbatim from check.rs:
//! - type_of — LSP-caching outer wrapper (records every inferred
//!   type into `expr_types` for hover queries)
//! - type_of_inner — the per-Expr dispatch match; most arms are
//!   thin delegates into `check_type_of_*` sibling modules
//!
//! Bodies unchanged. `member_type` lives in [`super::member_type`].

use super::*;
use crate::ast::type_ann::literal::Lit;

impl Checker {
    /// v0.3 #5 LSP — outer wrapper that records every successful
    /// type-of result into `expr_types` so the LSP hover handler
    /// can answer position queries without re-running the typecheck
    /// pipeline. Recursive calls hit this same wrapper, so deeply
    /// nested Exprs all get their inferred type cached.
    ///
    /// Answers the operand view ([`Type::operand_view`]): a `never`
    /// call reads as the `undefined` every consumer already handles.
    /// A union answers [`Type::lane`], the `Any` its value travels as.
    pub(crate) fn type_of(&mut self, ast: &Ast, eid: ExprId) -> Result<Type, String> {
        let result = crate::check_assignable::class_crossing::typing(ast, eid, || {
            self.type_of_inner(ast, eid)
        });
        result.map(|t| self.record_type(ast, eid, t.operand_view()).lane())
    }

    /// [`Self::type_of`] keeping `Never`, for the sites that only ask
    /// whether a value fits a declared slot (an annotated binding's
    /// initializer, a `return`): bottom fits every slot.
    pub(crate) fn type_of_raw(&mut self, ast: &Ast, eid: ExprId) -> Result<Type, String> {
        let result = crate::check_assignable::class_crossing::typing(ast, eid, || {
            self.type_of_inner(ast, eid)
        });
        result.map(|t| {
            let never = t == Type::Never;
            let seen = self.record_type(ast, eid, t.operand_view());
            if never { Type::Never } else { seen }
        })
    }

    /// Type of one expression, before the memo/cycle bookkeeping in
    /// [`Self::type_of`].
    ///
    /// r380 file-size — the twenty-seven arms are split in two by
    /// POSITION, not regrouped: the patterns are distinct `Expr`
    /// variants so none can shadow another and the relative order
    /// carries nothing. The first half falls through to the second,
    /// which keeps the literal catch-all.
    fn type_of_inner(&mut self, ast: &Ast, eid: ExprId) -> Result<Type, String> {
        match ast.get_expr(eid) {
            Expr::Ident(name) => {
                // Resolution order: local binding → module global →
                // built-in namespace (console/Math/Object/Array/...) →
                // synthesized intrinsic fn (__torajs_*) → manual cycle collection /
                // distinguished literal (undefined / NaN / Infinity) →
                // unknown identifier error. See
                // [`crate::check_type_of_ident::check`].
                crate::check_type_of_ident::check(self, ast, eid, name)
            }
            // A slot's own undefined stands where a value of the slot's
            // type is expected, and the lowering gives it that width's
            // undefined, so it types as the annotation it carries rather
            // than as `Type::Undefined`.
            Expr::UndefSlot(ann) => crate::check_type_ann::resolve_type_ann_full(
                ann,
                &self.aliases,
                &[],
                &self.generic_alias_decls,
            )
            .ok_or_else(|| format!("unresolvable async tail type `{ann}`")),
            Expr::Member { obj, name } => {
                // rotation 233 — a parser-minted `await e` read
                // (`Ast::await_value_reads`) dispatches by TYPE per
                // §27.7.5.1 (`awaited`), never the field lookup a
                // user's `{value: T}` struct would win (`await
                // {value: 1}` used to answer `1`).
                if ast.await_value_reads.contains(&eid) {
                    let obj_ty = self.type_of(ast, *obj)?;
                    return Ok(self.awaited(ast, obj_ty));
                }
                crate::check_type_of_member::check(
                    self,
                    ast,
                    eid,
                    obj,
                    name,
                    ast.dstr_default_member_loads.contains(&eid)
                        || ast.index_spelled_props.contains(&eid),
                )
            }
            Expr::Index { obj, index } => {
                // V3-18 index-expression — `obj[index]` Number-index
                // narrow + String/Array<T> receiver narrow. See
                // [`crate::check_type_of_index::check`].
                crate::check_type_of_index::check(self, ast, eid, *obj, *index)
            }
            Expr::Array(elements) => {
                // T-10.c / P0.10 / S134 / S141 — array literal
                // typecheck (empty default Array<Any>; per-element
                // value type incl. spread sources Array<T>/String/Set;
                // anchor + heterogeneous → Array<Any> widen). See
                // [`crate::check_type_of_array::check`].
                crate::check_type_of_array::check(self, ast, elements)
            }
            Expr::Spread { .. } => Err("spread `...` is only valid inside an array literal".into()),
            Expr::ObjectLit { fields } => {
                // ObjectLit type-build: spread member sentinel
                // `__spread__` unfolds source struct fields;
                // inline members win on key collision; final
                // type is freshly-merged Type::Struct. See
                // [`crate::check_type_of_object_lit::check`].
                crate::check_type_of_object_lit::check(self, ast, fields)
            }
            Expr::Call { callee, args } => {
                crate::check_type_of_call::check_call_expr(self, ast, eid, callee, args)
            }
            Expr::BinOp { op, left, right } => {
                // 8 op-family per-shape rules (Add /
                // Sub-Mul-Div-Mod / Pow / Bitwise / UShr /
                // Lt-Gt-Le-Ge / Eq-Neq-LooseEq-LooseNeq /
                // LAnd-LOr). See
                // [`crate::check_type_of_binop::check`].
                crate::check_type_of_binop::check(self, ast, eid, *op, (*left, *right))
            }
            Expr::Unary { op, expr } => {
                // V3-18 m1.h.2 / m1.f / m1.h.4 / V3-02 — `!` / `-`
                // / `+` / `~` per-op type rules (ToBoolean for `!`;
                // ToNumber/Int32 for the rest; BigInt special-cases;
                // Any → Any). See
                // [`crate::check_type_of_unary::check`].
                crate::check_type_of_unary::check(self, ast, eid, *op, *expr)
            }
            Expr::Assign { target, value } => {
                // Target-shape dispatch (Ident / Member / Index /
                // invalid). See
                // [`crate::check_type_of_assign::check`].
                crate::check_type_of_assign::check(self, ast, eid, *target, *value)
            }
            Expr::ArrowFn {
                params,
                return_type,
                body,
            } => {
                // Non-capturing arrow (lift_arrow_fns survivor). See
                // [`crate::check_type_of_fn::check_arrow_fn`].
                crate::check_type_of_fn::check_arrow_fn(self, ast, params, return_type, body)
            }
            Expr::Closure { fn_name, captures } => {
                // Lifted FnDecl with capture types resolved in outer
                // scope + lazy body walk. See
                // [`crate::check_type_of_fn::check_closure`].
                crate::check_type_of_fn::check_closure(self, ast, eid, fn_name, captures)
            }
            // M5.1 — desugar_classes flattens these out before check runs.
            // Reaching here is an internal compiler error, not a user error.
            Expr::This => panic!("internal: bare `this` reached check.rs (desugar didn't run?)"),
            Expr::New {
                class_name, args, ..
            } => {
                // 7 built-in classes (WeakRef / WeakMap / WeakSet /
                // Map / Set / Array / RegExp) with their constructor
                // arg shape rules — user classes are pre-rewritten
                // to `__new_<C>(…)` Call by `desugar_classes`. See
                // [`crate::check_type_of_new::try_check`].
                if let Some(r) = crate::check_type_of_new::try_check(self, ast, class_name, args) {
                    return r;
                }
                panic!("internal: `new {class_name}` reached check.rs (desugar didn't run?)")
            }
            _ => self.type_of_inner_tail(ast, eid),
        }
    }

    /// Second positional half of [`Self::type_of_inner`].
    fn type_of_inner_tail(&mut self, ast: &Ast, eid: ExprId) -> Result<Type, String> {
        match ast.get_expr(eid) {
            // S-NEW 刀 2 — `new <expr>()`. Nothing static can be said
            // about the result: whether the callee is a constructor at
            // all is §7.2.4 IsConstructor, answered at run time by
            // `__torajs_anyv_construct`, which raises a TypeError when
            // it is not. The callee and arguments are still walked so
            // anything wrong inside them is reported on its own terms.
            // A dynamic `...spread` argument walks its SOURCE, not
            // the spread node (the call route's spread lane, mirrored
            // here — argc is §13.3.8.1's runtime fact; iterability of
            // the source is §7.4.2 GetIterator's runtime question).
            Expr::NewDynamic { callee, args } => {
                let callee = *callee;
                for a in args.clone() {
                    match ast.get_expr(a) {
                        Expr::Spread { expr } => {
                            self.type_of(ast, *expr)?;
                        }
                        _ => {
                            self.type_of(ast, a)?;
                        }
                    }
                }
                self.type_of(ast, callee)?;
                Ok(Type::Any)
            }
            Expr::Super { .. } => {
                panic!("internal: `super(...)` reached check.rs (desugar didn't run?)")
            }
            Expr::Ternary {
                cond,
                then_branch,
                else_branch,
            } => {
                // V3-18 ternary-narrow wedge + Nullable<T>
                // branch widen. See
                // [`crate::check_type_of_ternary::check`].
                crate::check_type_of_ternary::check(self, ast, *cond, *then_branch, *else_branch)
            }
            Expr::TypeOf { expr } => {
                // V3-18 m1.h.3 / m1.h.20 — `typeof expr` → String
                // with known-builtin Ident / namespace-member short-
                // circuit. See
                // [`crate::check_type_of_misc::check_typeof`].
                crate::check_type_of_misc::check_typeof(self, ast, *expr)
            }
            Expr::InstanceOf { expr, rhs } => {
                // `x instanceof C` → Boolean. See
                // [`crate::check_type_of_misc::check_instanceof`].
                crate::check_type_of_misc::check_instanceof(self, ast, *expr, *rhs)
            }
            Expr::Delete { expr } => {
                // ES §13.5.1 — `delete obj.k` / `delete obj[k]` →
                // Boolean. Admitted for an `any`-typed receiver
                // (dynobj world) with a string key; typed receivers
                // (fixed struct layouts, arrays) and numeric keys
                // (array holes) are recorded loud boundaries. The
                // absent-key case is legal (answers true), so only
                // the receiver is typechecked — never the property.
                crate::check_type_of_delete::check_delete(self, ast, *expr)
            }
            Expr::Nullish { lhs, rhs } => {
                // `lhs ?? rhs` — Nullable/Null/Undef/Any lhs +
                // rhs T or Nullable<T>; non-nullable lhs → lhs
                // type. See
                // [`crate::check_type_of_misc::check_nullish`].
                crate::check_type_of_misc::check_nullish(self, ast, *lhs, *rhs)
            }
            Expr::OptChain { obj, name } => {
                // P3.5 — `obj?.field` returns Type::Any per ES
                // §13.3.9 (Nullable/Null/Undefined/Any obj); plain
                // obj → concrete member type. See
                // [`crate::check_type_of_misc::check_opt_chain`].
                crate::check_type_of_misc::check_opt_chain(self, ast, eid, *obj, name)
            }
            Expr::OptIndex { obj, index } => {
                // Chunk 703 — `obj?.[index]` element access, same
                // nullish contract as OptChain. See
                // [`crate::check_type_of_misc::check_opt_index`].
                crate::check_type_of_misc::check_opt_index(self, ast, eid, *obj, *index)
            }
            Expr::OptCall { callee, args } => {
                // Chunk 705 — `callee?.(args…)` optional call, same
                // nullish contract; plain callee delegates to the
                // Call checker. See
                // [`crate::check_type_of_misc::check_opt_call`].
                crate::check_type_of_misc::check_opt_call(self, ast, eid, *callee, args)
            }
            Expr::PostIncr { target, .. } => {
                // `x++` / `x--` — Number target → Number result.
                // See [`crate::check_type_of_post_incr::check_post_incr`].
                crate::check_type_of_post_incr::check_post_incr(self, ast, *target)
            }
            // V3-18 m1.h.6 — comma operator `(a, b)` evaluates left
            // (side effects, value discarded) then right; result type
            // = right's type. Both sub-expressions still type-checked.
            Expr::Sequence { left, right } => {
                // V3-18 m1.h.6 — comma operator. See
                // [`crate::check_type_of_misc::check_sequence`].
                crate::check_type_of_misc::check_sequence(self, ast, *left, *right)
            }
            // V3-07 — `expr as T` TS type assertion. Typecheck the
            // inner expression for side effects (so it still
            // participates in move tracking + sub-expression validation),
            // then return the asserted target type. Spec-strict TS
            // narrows assertion compatibility (`x as Foo` requires
            // either side to be assignable to the other); we accept
            // unconditionally for now — matches `as any` widening +
            // the common downcast pattern. Full bidirectional
            // assignability check lands when test262 surfaces a case
            // that requires it.
            Expr::As { expr, ty_ann } => {
                // V3-07 / V3-18 — TS type assertion + non-null
                // assertion (`x!` encoded ty_ann = "__nonnull__").
                // See [`crate::check_type_of_misc::check_as`].
                crate::check_type_of_misc::check_as(self, ast, (eid, *expr), ty_ann)
            }
            literal => Ok(literal_type_of(literal)),
        }
    }
}

/// Literal / oddball variants of [`Checker::type_of_inner`] — no
/// child typing needed, the variant IS the type (chunk 776
/// extraction; reached as the dispatch match's catch-all — a NEW
/// composite variant landing here panics loudly instead of silently
/// mistyping).
///
/// - P4.5 — `new.target` is Type::Any. Inside a ctor body
///   desugar_classes rewrites to Ident("__new_target"); outside
///   ctors the bare NewTarget resolves to Any (spec §13.3.10 says
///   `undefined` outside ctor; tagged ANY_UNDEF at the SSA layer).
/// - P1.3 — `let x;` (no init) gives x the value `undefined` per ES
///   spec §8.1 / §14.3.2 (Type::Undefined first-class: typeof
///   answers "undefined", strict-eq distinguishes from null; still
///   resolved by `desugar_uninit_let` when a follow-up assignment
///   exists).
/// - Regex literal `/pat/flags` — `Type::RegExp`; pattern + flags
///   validate at runtime in `__torajs_regex_compile`, and method
///   dispatch resolves through the Member arm.
fn literal_type_of(e: &Expr) -> Type {
    match e {
        Expr::NewTarget => Type::Any,
        // a literal's own type is its literal type (TS §3.2.10), which
        // every consumer reads as the base type ([`Type::lane`])
        Expr::String(_) | Expr::Number(_) | Expr::Bool(_) => {
            Type::Literal(Lit::of_expr(e).expect("a literal expression"))
        }
        Expr::BigInt { .. } => Type::BigInt,
        Expr::Null => Type::Null,
        Expr::Uninit => Type::Undefined,
        // An array-literal elision reads as undefined (§13.2.4);
        // the hole marking is lower_array's business.
        Expr::Elision => Type::Undefined,
        Expr::Regex { .. } => Type::RegExp,
        other => {
            panic!("type_of_inner: composite variant fell through to literal_type_of: {other:?}")
        }
    }
}
