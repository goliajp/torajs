//! Which functions and class methods called through an `any` value get
//! an all-`any` twin. A slot that may not hold what such a call hands
//! it (a missing argument's `undefined`, another kind of value) is the
//! twin's to bind, by the same verdict a literal method is twinned by;
//! a slot that travels as `any` binds every argument itself. The mono
//! adapter reaches the twin only when its own verdict on the lowered
//! slot type agrees (`arg_slot_lossy`), so the two are held equal.

use torajs_codegen::isa::{Arm64, Isa};
use torajs_core::ssa::{Function, Module};
use torajs_core::{check, lexer, parser, ssa_lower};

fn lower(src: &str) -> Module {
    let tokens = lexer::tokenize(src).expect("fixture lexes");
    let mut ast = parser::parse(src, &tokens).expect("fixture parses");
    ast.source = src.to_string();
    ast.warm_newline_cache();
    crate::ast_pipeline::run_ast_prelude(&mut ast).expect("prelude");
    crate::ast_pipeline::run_ast_desugar_pipeline(&mut ast).expect("desugar");
    let artifacts = check::check_with_arity(&ast).expect("fixture checks");
    ssa_lower::lower_with_arity(&ast, &artifacts, Arm64::FACTS)
}

/// (parameter as written, whether its function keeps a twin). Every
/// parameter is named `p`, so it names its slot in the lowered body.
const SLOTS: &[(&str, bool)] = &[
    ("p: any", false),
    ("p: number | string", false),
    ("p?: number", false),
    ("p: number | null", false),
    ("...p: any[]", false),
    ("p: number", true),
    ("p: string", true),
    ("p: { a: number }", true),
    ("p: bigint", true),
    ("p: Date", true),
    ("p: Map<string, number>", true),
    ("p: symbol", true),
    ("...p: number[]", true),
    ("...p: string[]", true),
];

/// Each `any` alias has a name of its own: the width analysis keys
/// same-named locals of one function together, and an alias shared
/// with an `any` slot's function widens a typed rest to `any[]`.
fn source() -> String {
    let mut src = String::new();
    for (i, (p, _)) in SLOTS.iter().enumerate() {
        src += &format!("function f{i}({p}): number {{ return 0 }}\n");
        src += &format!("class C{i} {{ m({p}): number {{ return 0 }} }}\n");
        src += &format!("class S{i} {{ static s({p}): number {{ return 0 }} }}\n");
        src += &format!("{{ const g{i}: any = f{i}; console.log(g{i}()) }}\n");
        src += &format!("{{ const o{i}: any = new C{i}(); console.log(o{i}.m()) }}\n");
        src += &format!("{{ const k{i}: any = S{i}; console.log(k{i}.s()) }}\n");
    }
    src
}

fn func<'m>(m: &'m Module, name: &str) -> &'m Function {
    (m.funcs.iter())
        .find(|f| f.name == name)
        .unwrap_or_else(|| panic!("no lowered function `{name}`"))
}

/// Does the mono adapter hand a call off `any` to the twin for `f`'s
/// slot `p`?
fn adapter_hands_over(m: &Module, f: &Function, rest: bool) -> bool {
    let slot = (f.params.iter())
        .map(|v| &f.values[v.0 as usize])
        .find(|v| v.name.as_deref() == Some("p"))
        .unwrap_or_else(|| {
            let names: Vec<_> = (f.params.iter())
                .map(|v| &f.values[v.0 as usize])
                .map(|v| (v.name.clone(), v.ty))
                .collect();
            panic!("`{}` has no slot `p`: {names:?}", f.name)
        });
    ssa_lower::arg_slot_lossy(slot.ty, &m.arr_layouts, rest)
}

#[test]
fn a_function_or_method_reached_through_any_is_twinned_for_each_lossy_slot() {
    let m = lower(&source());
    let has = |name: &str| m.funcs.iter().any(|f| f.name == name);
    for (i, (written, twin)) in SLOTS.iter().enumerate() {
        let rest = written.starts_with("...");
        for (mono, name) in [
            (format!("f{i}"), format!("f{i}$$anyws")),
            (format!("__cm_C{i}__m"), format!("__cmany_C{i}__m")),
            (format!("__sm_S{i}__s"), format!("__smany_S{i}__s")),
        ] {
            let minted = has(&name);
            let hands_over = adapter_hands_over(&m, func(&m, &mono), rest);
            assert_eq!(
                minted, hands_over,
                "`{written}`: `{name}` minted {minted}, adapter hands the call over {hands_over}"
            );
            assert_eq!(minted, *twin, "`{written}`: `{name}` minted {minted}");
        }
    }
}

/// Without a call that may hand a method its arguments unchecked, no
/// method takes a twin for its slots alone.
#[test]
fn a_method_no_call_through_any_reaches_takes_no_twin_for_its_slots() {
    let mut src = String::new();
    for (i, (p, _)) in SLOTS.iter().enumerate() {
        src += &format!("class C{i} {{ m({p}): number {{ return 0 }} }}\n");
        src += &format!("class S{i} {{ static s({p}): number {{ return 0 }} }}\n");
        src += &format!("console.log(typeof new C{i}(), S{i}.name)\n");
    }
    let m = lower(&src);
    let twins: Vec<&str> = (m.funcs.iter())
        .map(|f| f.name.as_str())
        .filter(|n| n.starts_with("__cmany_") || n.starts_with("__smany_"))
        .collect();
    assert!(twins.is_empty(), "minted {twins:?}");
}

/// A key called off `any` twins the method of a class only when an
/// instance of that class may reach an `any` value.
#[test]
fn a_method_called_off_any_takes_a_twin_only_where_its_instances_may_reach_any() {
    let mut src = String::new();
    for i in 0..5 {
        src += &format!("class C{i} {{ m(p: bigint): number {{ return 0 }} }}\n");
        src += &format!("const c{i} = new C{i}(); console.log(c{i}.m(1n))\n");
    }
    src += "const o: any = c0; console.log(o.m())\n";
    src += "const xs = [c1]; console.log(xs.length, xs[0].m(2n))\n";
    src += "function keep(x: any) { return x }\nconsole.log(typeof keep(c2))\n";
    src += "const ys = [c4]; const y: any = ys; console.log(y.length)\n";
    let m = lower(&src);
    let mut twins: Vec<&str> = (m.funcs.iter())
        .map(|f| f.name.as_str())
        .filter(|n| n.starts_with("__cmany_"))
        .collect();
    twins.sort_unstable();
    assert_eq!(twins, ["__cmany_C0__m", "__cmany_C2__m", "__cmany_C4__m"]);
}
