//! A known memory-safety gap, pinned as it stands.
//!
//! An array block that an `any` alias filled (`[]` handed to the any
//! lane, an element read out of an aliased array) reaches a parameter
//! typed `number[]` and is entered unchecked: the boxed adapter
//! unboxes it straight into the typed body, and an inlined callback
//! turns the element's word into the pointer without a test. The typed
//! body then reads and writes typed elements in that block. These tests
//! lock that shape so a change to it is a deliberate one: whoever closes
//! the gap at the receiving points rewrites them along with it.

use torajs_codegen::isa::{Arm64, Isa};
use torajs_core::ssa::{Function, InstKind, Module, Operand, Terminator, ValueId};
use torajs_core::{check, lexer, parser, ssa_lower};

fn lower(src: &str) -> Module {
    let tokens = lexer::tokenize(src).expect("fixture lexes");
    let mut ast = parser::parse(src, &tokens).expect("fixture parses");
    ast.source = src.to_string();
    ast.warm_newline_cache();
    torajs_unit_build::run_ast_prelude(&mut ast).expect("prelude");
    torajs_unit_build::run_ast_desugar_pipeline(&mut ast).expect("desugar");
    let artifacts = check::check_with_arity(&ast).expect("fixture checks");
    ssa_lower::lower_with_arity(&ast, &artifacts, Arm64::FACTS)
}

fn func<'m>(m: &'m Module, name: &str) -> &'m Function {
    (m.funcs.iter().find(|f| f.name == name)).unwrap_or_else(|| panic!("`{name}` lowered"))
}

fn insts(f: &Function) -> impl Iterator<Item = &InstKind> {
    f.blocks.iter().flat_map(|b| &b.insts).map(|i| &i.kind)
}

/// The names of every function `f` calls directly.
fn callees<'m>(m: &'m Module, f: &Function) -> Vec<&'m str> {
    insts(f)
        .filter_map(|k| match k {
            InstKind::Call(fid, _) => Some(m.funcs[fid.0 as usize].name.as_str()),
            _ => None,
        })
        .collect()
}

fn has_cond_br(f: &Function) -> bool {
    (f.blocks.iter()).any(|b| matches!(b.term, Terminator::CondBr { .. }))
}

/// The instruction that defines `v` in `f`.
fn def_of(f: &Function, v: ValueId) -> Option<&InstKind> {
    (f.blocks.iter().flat_map(|b| &b.insts))
        .find(|i| i.result == Some(v))
        .map(|i| &i.kind)
}

/// `f` writes a constant into an array element: a typed element store,
/// not a boxed one.
fn writes_typed_element(f: &Function) -> bool {
    insts(f).any(|k| match k {
        InstKind::StoreDyn(v, _, _) | InstKind::StoreDynScaled8(v, _, _) => {
            matches!(v, Operand::ConstI64(_) | Operand::ConstF64(_))
        }
        _ => false,
    })
}

fn reaches_any_lane_array(m: &Module, f: &Function) -> bool {
    callees(m, f).iter().any(|c| c.contains("arr_any"))
}

/// The adapter that takes a call through the any lane hands the block
/// to the typed body as it is: one straight block, no test of the
/// block's element kind, no detour to a widened twin.
fn assert_adapter_passes_block(m: &Module, adapter: &str, body: &str) {
    let a = func(m, adapter);
    assert!(!has_cond_br(a), "`{adapter}` tests what it unboxes");
    let calls = callees(m, a);
    assert!(calls.contains(&body), "{calls:?}");
    let users: Vec<_> = (calls.iter())
        .filter(|c| !c.starts_with("__torajs_"))
        .collect();
    assert_eq!(users, [&body], "`{adapter}` reaches another body");
    let b = func(m, body);
    assert!(writes_typed_element(b), "`{body}` writes no typed element");
    assert!(!reaches_any_lane_array(m, b), "`{body}` reads the any lane");
}

#[test]
fn adapter_enters_a_typed_body_with_any_block() {
    let src = r#"
class A { m(xs: number[]): number[] { xs.push(1); return xs; } }
class B { m(xs: number[]): number[] { xs.push(2); return xs; } }
function show() {
const mp = new Map<string, any>(); mp.set("k", new A());
const r = (mp.get("k") as A).m([]);
console.log({ v: r });
console.log({ w: new B().m([3]) });
}
show();
"#;
    let m = lower(src);
    assert_adapter_passes_block(&m, "__boxed___cm_A__m", "__cm_A__m");
}

#[test]
fn adapter_of_one_class_enters_its_body() {
    let src = r#"
class A { m(xs: number[]): number[] { xs.push(1); return xs; } }
function show() {
const mp = new Map<string, any>(); mp.set("k", new A());
const r = (mp.get("k") as A).m([]);
console.log({ v: r });
}
show();
"#;
    let m = lower(src);
    assert_adapter_passes_block(&m, "__boxed___cm_A__m", "__cm_A__m");
}

#[test]
fn adapter_answering_a_number_enters_its_body() {
    let src = r#"
class A { m(xs: number[]): number { xs.push(1); return xs.length; } }
class B { m(xs: number[]): number { xs.push(2); return xs.length; } }
function show() {
const mp = new Map<string, any>(); mp.set("k", new A());
const n = (mp.get("k") as A).m([]);
console.log({ n });
console.log({ w: new B().m([3]) });
}
show();
"#;
    let m = lower(src);
    assert_adapter_passes_block(&m, "__boxed___cm_A__m", "__cm_A__m");
}

#[test]
fn inlined_callback_takes_the_element_word_as_its_block() {
    let src = r#"
const ns: (number[] | null | undefined)[] = [null, undefined, [1, 2]];
ns.forEach(x => { if (x) { x.push(9); x[0] = 4; } });
console.log(JSON.stringify(ns));
"#;
    let m = lower(src);
    let main = func(&m, "main");
    let is_cb = |f: &Function| f.name.starts_with("__closure_");
    let cb = m
        .funcs
        .iter()
        .position(is_cb)
        .expect("the callback lowered");
    let args = insts(main)
        .find_map(|k| match k {
            InstKind::Call(fid, a) if fid.0 as usize == cb => Some(a.clone()),
            _ => None,
        })
        .expect("main calls the callback directly");
    let Some(Operand::Value(elem)) = args.last() else {
        panic!("the element rides as a value: {args:?}")
    };
    assert!(
        matches!(def_of(main, *elem), Some(InstKind::IntToPtr(_))),
        "{:?}",
        def_of(main, *elem)
    );
    let body = &m.funcs[cb];
    assert!(
        writes_typed_element(body),
        "the callback writes no typed element"
    );
    assert!(
        !reaches_any_lane_array(&m, body),
        "the callback reads the any lane"
    );
}
