//! Parse entry points — `parse` / `parse_into` /
//! `parse_into_eval`, split from `parser.rs` when the r438
//! span-snapshot rework left it 2 lines under the 500 limit (the
//! r438 watch\'s predicted cut: the parse_into double-entry family).
//! The `Parser` struct and its grammar impls stay with the parent;
//! this file only constructs the machine and runs a whole program
//! through it.

use super::*;

mod labelled_fn;
pub(crate) mod synth;

pub fn parse(source: &str, tokens: &[Spanned]) -> Result<Ast, String> {
    let mut ast = Ast::default();
    parse_into(source, tokens, &mut ast)?;
    Ok(ast)
}

/// [`parse`] for a whole program of a known goal. Under the Script goal
/// the top level reads `await` as a name wherever that reading parses
/// (§13.1.1); a program of the Module goal parses as [`parse`] does.
pub fn parse_program(
    source: &str,
    tokens: &[Spanned],
    script_goal: bool,
    dialect: Dialect,
) -> Result<Ast, String> {
    let mut ast = Ast::default();
    let goal = Goal {
        script_goal,
        dialect,
        ..Goal::NESTED
    };
    parse_goal(source, tokens, &mut ast, goal)?;
    Ok(ast)
}

/// Phase K.2 — append-mode parse. Parses `tokens` into the existing
/// `target` AST, sharing its `exprs` arena so any newly-minted ExprIds
/// continue numbering from `target.exprs.len()`. Returns the index of
/// the first appended Stmt in `target.stmts` (caller can drain from
/// there to extract just the new section).
///
/// Used by [`parse`] and by the desugars that inject a helper's source
/// (the async driver, the generator and for-of helpers,
/// `Array.fromAsync`, `DisposableStack`) to merge that AST into the
/// program's without an ExprId remap pass; module files go through
/// [`parse_into_as`], which shares this body. Every Expr landed via
/// `add_expr`, which mints a fresh u32 from the current `exprs.len()`,
/// so values originating in the merged source are already indexed
/// correctly within the arena.
///
/// The Parser-internal `desugar_id` counter is seeded with the current
/// arena length so any temp-name minting (`__step_<n>`, etc.) emitted
/// by parse-time desugars in the merged source can't collide with
/// names already minted while parsing earlier sources.
pub fn parse_into(source: &str, tokens: &[Spanned], target: &mut Ast) -> Result<usize, String> {
    parse_into_eval(source, tokens, target, false, false)
}

/// [`parse_into`] for a module file, whose extension picks its
/// [`Dialect`].
pub fn parse_into_as(
    source: &str,
    tokens: &[Spanned],
    target: &mut Ast,
    dialect: Dialect,
) -> Result<usize, String> {
    let goal = Goal {
        dialect,
        ..Goal::NESTED
    };
    parse_goal(source, tokens, target, goal)
}

/// [`parse_into_as`] for an imported module file whose text starts at
/// byte `text_at` of `source` = [`Ast::module_text`], the one text every
/// span consumer slices, and whose tokens' spans index it: its class
/// declarations keep their spans, which a nested parse whose text is
/// kept nowhere has to drop.
pub(crate) fn parse_module_into(
    source: &str,
    tokens: &[Spanned],
    target: &mut Ast,
    dialect: Dialect,
    text_at: u32,
) -> Result<usize, String> {
    let goal = Goal {
        dialect,
        text_at,
        ..Goal::NESTED
    };
    parse_goal(source, tokens, target, goal)
}

/// Eval-source variant of [`parse_into`], carrying the two facts about
/// the text that only its CALL SITE knows.
///
/// §19.2.1.1 PerformEval decides SuperProperty legality from the call
/// site's environment (steps 4-6: direct eval within a method context
/// may contain `super.x`), which a fresh parse of the eval text cannot
/// see — the eval desugar passes the verdict in as `super_prop_ok`.
///
/// `strict` is step 2's other half: a DIRECT eval's code is strict mode
/// code when the CALLING code is (§19.2.1.1 step 8 / §11.2.2), and the
/// call site is the only place that knows. Seeding `in_strict_fn` with
/// it is what puts the eval text under the judges the parser already
/// owns — `yield` and the §12.7.2 reserved words as identifiers, the
/// Annex B function-declaration positions, duplicate parameters, `with`
/// — rather than growing a second spelling of each for eval. (A whole
/// program cannot use this lane: its goal is stamped only after the
/// parse, which is why those judges have goal-half gates at all.)
pub fn parse_into_eval(
    source: &str,
    tokens: &[Spanned],
    target: &mut Ast,
    super_prop_ok: bool,
    strict: bool,
) -> Result<usize, String> {
    let goal = Goal {
        super_prop_ok,
        strict,
        ..Goal::NESTED
    };
    parse_goal(source, tokens, target, goal)
}

/// What a parse's caller knows about its text.
#[derive(Clone, Copy)]
struct Goal {
    super_prop_ok: bool,
    strict: bool,
    script_goal: bool,
    dialect: Dialect,
    /// where the parsed file starts in the source text; nonzero for a
    /// module file placed in [`Ast::module_text`], whose spans index it
    text_at: u32,
}

impl Goal {
    const NESTED: Goal = Goal {
        super_prop_ok: false,
        strict: false,
        script_goal: false,
        dialect: Dialect::Ts,
        text_at: 0,
    };
}

fn parse_goal(
    source: &str,
    tokens: &[Spanned],
    target: &mut Ast,
    goal: Goal,
) -> Result<usize, String> {
    let Goal {
        super_prop_ok,
        strict,
        script_goal,
        dialect,
        text_at,
    } = goal;
    // Which `__`-prefixed names did the PROGRAM spell? Recorded from
    // the token stream, before the parser starts minting Ident nodes
    // of its own with that prefix (doc on the pass). Every stream that
    // feeds this Ast passes through here — the whole program, each
    // imported module, each direct `eval` source — and the set
    // accumulates across them.
    crate::ast::record_source_dunder_idents(target, tokens);
    // annexB §B.1.1 / §B.1.2 legacy-octal spellings, from the same
    // stream and for the same reason — the question is what the program
    // wrote, and a `Token::Number(8.0)` cannot say whether that was `8`
    // or `010`. Its span can, so the pass reads the text back.
    crate::ast::record_legacy_octal_sites(target, source, tokens);
    let stmt_offset = target.stmts.len();
    let id_offset = target.exprs.len() as u32;
    // 420-06 — a NESTED parse (lib / eval / builtin-injection source
    // appended to a non-empty arena) records class spans that index
    // ITS source text, not `ast.source`; slicing the main text with
    // them is garbage or out of bounds (the disposable-stack inject
    // panicked erase_types). Snapshot the WHOLE table and restore it
    // on exit: a key-only snapshot dropped the nested parse's new
    // entries but let a same-named nested class OVERWRITE the main
    // file's row in place (knife D — `class S1` in both entry and
    // lib), handing the entry's toString slice a span into the lib's
    // text. A whole-program parse starts from an empty arena and
    // keeps its spans.
    let nested_spans_snapshot = (stmt_offset > 0 || id_offset > 0).then(|| {
        (
            target.class_decl_spans.clone(),
            target.class_decl_spans_by_decl.clone(),
        )
    });
    // Same nested-parse story for the program-level `"use strict"`
    // verdict: an imported module is its own program and an eval text
    // is its own Script, so neither may answer the question "did the
    // ENTRY say it" (the field's doc). Snapshot and restore.
    let nested_prologue =
        (stmt_offset > 0 || id_offset > 0).then_some(target.program_strict_prologue);
    let prior_kinds = super::fn_kind_split::PriorKinds {
        async_fns: target.async_fns.clone(),
        async_gens: target.async_generator_fns.clone(),
    };
    let taken = std::mem::take(target);
    let mut p = Parser {
        source,
        tokens,
        pos: 0,
        type_close_peel: 0,
        type_ann_depth: 0,
        in_arrow_ret_ann: false,
        keep_literals: false,
        pattern_binds_lexically: true,
        ast: taken,
        desugar_id: id_offset,
        generator_fns: std::collections::HashMap::new(),
        current_class: None,
        current_class_decl_id: 0,
        class_stack: Vec::new(),
        class_body_stmt_depths: Vec::new(),
        in_instance_field_init: false,
        field_init_classes: std::collections::HashMap::new(),
        in_class_heritage: false,
        in_for_init: false,
        bare_logical: false,
        in_gen_class_method: false,
        gen_recv_minted: false,
        invalid_target_ids: std::collections::HashSet::new(),
        in_async_gen: false,
        in_generator: false,
        in_strict_fn: strict,
        pending_async_fn_expr: false,
        static_this_class: None,
        class_member_declare: false,
        super_call_allowed: false,
        super_prop_allowed: super_prop_ok,
        current_class_has_parent: false,
        synth_classes: Vec::new(),
        synth_classes_local: Vec::new(),
        stmt_depth: 0,
        enums: Default::default(),
        class_value_aliases: std::collections::HashMap::new(),
        yield_hoist_buf: Vec::new(),
        dstra_saw_yield: false,
        dstra_deferred_rest_ids: std::collections::HashSet::new(),
        dstra_stepwise_ids: std::collections::HashSet::new(),
        yield_hoist_allowed: true,
        in_formal_params: false,
        await_allowed: true,
        // The one place the two differ: a program's top level may
        // top-level-await (module goal) but is not an async body, so a
        // `await` in a BINDING position here is an ordinary Script-goal
        // name for `ast::triage_await_idents` to judge by goal.
        await_reserved: false,
        script_goal,
        dialect,
    };
    let result = p.parse_program();
    // Private `#x` references parse to `__privu_<site>__<raw>`
    // placeholders (their declaring class is undecidable mid-body);
    // resolve them against the recorded lexical scopes now that every
    // declaration of this file is in. Error paths skip it — the parse
    // failed and the arena is moot.
    let result = result.and_then(|r| {
        p.resolve_private_refs(id_offset)?;
        Ok(r)
    });
    *target = p.ast;
    if dialect == Dialect::Tsx {
        let pragmas = crate::ast::collect_jsx_pragmas(source, tokens, text_at as usize);
        target.jsx_pragmas.extend(pragmas);
    }
    if result.is_ok() {
        labelled_fn::unwrap_labelled_fn_decls(target, stmt_offset, id_offset as usize);
        crate::ast::ret_written::record_written_returns(target, stmt_offset, id_offset as usize);
        super::fn_kind_split::split_fn_kind_names(
            target,
            source,
            tokens,
            stmt_offset,
            id_offset as usize,
            &prior_kinds,
        );
    }
    if let Some((snap, snap_by_decl)) = nested_spans_snapshot {
        target.class_decl_spans = snap;
        if text_at == 0 {
            target.class_decl_spans_by_decl = snap_by_decl;
        }
    }
    if let Some(was) = nested_prologue {
        target.program_strict_prologue = was;
    }
    result?;
    Ok(stmt_offset)
}
