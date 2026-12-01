//! The checker type the lowering reads for the receiver of a built-in
//! `.then` / `.catch` call, taken from the program the lowerer walks
//! (the monomorphized one) and the type table it is handed, and the
//! parameter lane each handler is lowered with.

use torajs_codegen::isa::{Arm64, Isa};
use torajs_core::ast::{Ast, Expr};
use torajs_core::check::{self, CheckArtifacts, Type};
use torajs_core::{lexer, parser, ssa_lower};

fn checked(src: &str) -> (Ast, CheckArtifacts) {
    let tokens = lexer::tokenize(src).expect("fixture lexes");
    let mut ast = parser::parse(src, &tokens).expect("fixture parses");
    ast.source = src.to_string();
    ast.warm_newline_cache();
    super::super::run_ast_prelude(&mut ast).expect("prelude");
    super::super::run_ast_desugar_pipeline(&mut ast).expect("desugar");
    let artifacts = check::check_with_arity(&ast).expect("fixture checks");
    (ast, artifacts)
}

/// The receiver type of every `.then` / `.catch` call in `src`, in
/// source order, as `check_with_arity` hands them to the lowering.
fn receiver_types(src: &str) -> Vec<Option<Type>> {
    let (_, artifacts) = checked(src);
    let (types, mono): (_, &Ast) = (&artifacts.1, &artifacts.5.mono_ast);
    mono.exprs
        .iter()
        .filter_map(|e| {
            let Expr::Call { callee, .. } = e else {
                return None;
            };
            let Expr::Member { obj, name } = mono.get_expr(*callee) else {
                return None;
            };
            matches!(name.as_str(), "then" | "catch").then(|| types.get(obj).cloned())
        })
        .collect()
}

/// The parameter lane of every handler word the lowered `src` hands a
/// `then` / `catch` / `then2` kernel.
fn param_lanes(src: &str) -> Vec<u8> {
    let (ast, artifacts) = checked(src);
    let mut text = String::new();
    ssa_lower::lower_with_arity(&ast, &artifacts, Arm64::FACTS)
        .write_to(&mut text)
        .expect("module prints");
    let shift = torajs_abi::promise::PARAM_REPR_SHIFT;
    let mut lanes = Vec::new();
    for line in text
        .lines()
        .filter(|l| l.contains("= call __torajs_promise_"))
    {
        let Some((head, args)) = line.split_once('(') else {
            continue;
        };
        let args: Vec<&str> = args.trim_end_matches(')').split(", ").collect();
        let words: &[usize] = if head.ends_with("_then2") {
            &[2, 4]
        } else if [
            "_then_closure",
            "_then_simple",
            "_catch_closure",
            "_catch_simple",
        ]
        .iter()
        .any(|k| head.ends_with(k))
        {
            &[2]
        } else {
            &[]
        };
        for &i in words {
            let w: i64 = args[i].parse().expect("a constant handler word");
            lanes.push((w >> shift) as u8);
        }
    }
    lanes
}

const MK_UNTYPED: &str = "async function mk() { await 0; return [1, 2, 3]; }\n";

fn promise_any() -> Option<Type> {
    Some(Type::Promise(Box::new(Type::Any)))
}

#[test]
fn an_annotated_promise_any_binding_is_promise_any_at_each_receiver() {
    let cases = [
        "const q: Promise<any> = mk();\nfunction f(p: { a: number }): number { return 7; }\nconst r = await q.then(f);\nconsole.log(r);\n",
        "const q: Promise<any> = mk();\nfunction f(p: { a: number }): number { return 7; }\nconst h = f;\nconst r = await q.then(h);\nconsole.log(r);\n",
        "const q: Promise<any> = mk();\nconst r = await q.then((p: { a: number }) => 7);\nconsole.log(r);\n",
        "const q = mk();\nconst w: Promise<any> = q;\nfunction f(p: { a: number }): number { return 7; }\nconst r = await w.then(f);\nconsole.log(r);\n",
        "const q: Promise<any> = mk();\nconst r = await q.catch((p: { a: number }) => 7);\nconsole.log(r);\n",
        "const q: Promise<any> = mk();\nconst r = await q.then((v: number) => v, (p: { a: number }) => 7);\nconsole.log(r);\n",
    ];
    for body in cases {
        let src = format!("{MK_UNTYPED}{body}");
        let got = receiver_types(&src);
        assert!(!got.is_empty(), "no then call in {body:?}");
        assert!(
            got.iter().all(|t| *t == promise_any()),
            "{got:?} for {body:?}"
        );
    }
}

#[test]
fn a_typed_promise_any_return_and_a_narrower_mint_stay_promise_any() {
    let cases = [
        "async function mk(): Promise<any> { await 0; return [1, 2, 3] as any; }\nconst q: Promise<any> = mk();\nconst r = await q.then((p: { a: number }) => p.a);\nconsole.log(r);\n",
        "async function mk(): Promise<number[]> { await 0; return [1, 2, 3]; }\nconst q: Promise<any> = mk();\nfunction f(p: { a: number }): number { return 7; }\nconst r = await q.then(f);\nconsole.log(r);\n",
        "async function mk(): Promise<{ x: number }> { await 0; return { x: 1 }; }\nconst q: Promise<any> = mk();\nconst r = await q.then((cb: () => number) => cb());\nconsole.log(r);\n",
    ];
    for src in cases {
        let got = receiver_types(src);
        assert!(!got.is_empty(), "no then call in {src:?}");
        assert!(
            got.iter().all(|t| *t == promise_any()),
            "{got:?} for {src:?}"
        );
    }
}

#[test]
fn a_receiver_inside_a_specialized_generic_body_is_promise_any() {
    let src = format!(
        "{MK_UNTYPED}function g<T>(q: Promise<any>, t: T): Promise<number> {{\n  return q.then((p: {{ a: number }}) => 7);\n}}\nconsole.log(await g(mk(), 1));\nconsole.log(await g(mk(), \"s\"));\n"
    );
    // the generic body itself is never lowered and carries no entry;
    // each of its two specializations does
    let got = receiver_types(&src);
    let typed = got.iter().filter(|t| **t == promise_any()).count();
    assert_eq!((typed, got.len()), (2, 3), "{got:?}");
}

#[test]
fn a_typed_receiver_is_not_promise_any() {
    let src = "async function mk(): Promise<number[]> { await 0; return [1, 2, 3]; }\nconst q = mk();\nconst r = await q.then((p: number[]) => p.length);\nconsole.log(r);\n";
    let got = receiver_types(src);
    assert!(!got.is_empty());
    assert!(got.iter().all(|t| *t != promise_any()), "{got:?}");
}

const SHAPED: u8 = torajs_abi::promise::REPR_SHAPED;

#[test]
fn an_unproven_heap_slot_is_the_adapters_to_test() {
    let q = "const q: Promise<any> = mk();\n";
    let cases = [
        "function f(p: { a: number }): number { return 7; }\nconst r = q.then(f);\nconsole.log(await r);\n",
        "const r = q.then((p: { a: number }) => 7);\nconsole.log(await r);\n",
        "const r = q.then((p: { a: number }[]) => 7);\nconsole.log(await r);\n",
        "const r = q.then((cb: () => number) => cb());\nconsole.log(await r);\n",
        "const r = q.then((m: Map<string, number>) => m.size);\nconsole.log(await r);\n",
        "const r = q.then((s: Set<number>) => s.size);\nconsole.log(await r);\n",
        "const r = q.catch((p: { a: number }) => 7);\nconsole.log(await r);\n",
    ];
    for body in cases {
        let got = param_lanes(&format!("{MK_UNTYPED}{q}{body}"));
        assert_eq!(got, [SHAPED], "{body:?}");
    }
    let two = "const r = q.then((p: { a: number }) => 7, (e: { a: number }) => 8);\nconsole.log(await r);\n";
    assert_eq!(
        param_lanes(&format!("{MK_UNTYPED}{q}{two}")),
        [SHAPED, SHAPED]
    );
}

#[test]
fn a_rejection_is_unproven_whatever_the_receiver() {
    let src = "async function mk(): Promise<number[]> { await 0; return [1]; }\n\
        const q = mk();\n\
        const r = q.catch((p: number[]) => p);\nconsole.log(await r);\n\
        const r2 = q.then((p: number[]) => p, (e: number[]) => e);\nconsole.log(await r2);\n";
    let heap = torajs_abi::promise::REPR_HEAP;
    assert_eq!(param_lanes(src), [SHAPED, heap, SHAPED]);
}

#[test]
fn a_proven_or_scalar_slot_keeps_its_lane() {
    use torajs_abi::promise::{REPR_F64, REPR_HEAP, REPR_STR};
    let typed = "async function mk(): Promise<number[]> { await 0; return [1]; }\n\
        const q = mk();\nconst r = q.then((p: number[]) => p.length);\nconsole.log(await r);\n";
    assert_eq!(param_lanes(typed), [REPR_HEAP]);
    let q = "const q: Promise<any> = mk();\n";
    let num = "const r = q.then((n: number) => n);\nconsole.log(await r);\n";
    assert_eq!(param_lanes(&format!("{MK_UNTYPED}{q}{num}")), [REPR_F64]);
    let s = "const r = q.then((s: string) => s.length);\nconsole.log(await r);\n";
    assert_eq!(param_lanes(&format!("{MK_UNTYPED}{q}{s}")), [REPR_STR]);
}
