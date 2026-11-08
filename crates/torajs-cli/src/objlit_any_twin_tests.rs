//! Which `this`-reading literal methods called off an `any` alias get
//! an all-`any` twin. The front end mints one when a parameter slot
//! may not hold what such a call hands it; the mono adapter reaches it
//! only when its own verdict on the lowered slot types agrees
//! (`arg_slot_lossy`). A twin minted for slots the adapter takes as
//! they are is code no call reaches, and a slot the adapter hands over
//! with no twin minted binds a value nobody passed.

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

/// (parameter as written, whether the method keeps a twin). Every
/// parameter name is distinct, so it names its lowered method.
const SLOTS: &[(&str, bool)] = &[
    ("aAny: any", false),
    ("aUnk: unknown", false),
    ("aNone", false),
    ("aDflt = 1", false),
    ("aStrD: string = \"s\"", false),
    ("aOptN?: number", false),
    ("aOptB?: boolean", false),
    ("aNul: number | null", false),
    ("aNulB: boolean | null", false),
    ("aUndN: number | undefined", false),
    ("aOptNul?: number | null", false),
    ("aNS: number | string", false),
    ("aOptNS?: number | string", false),
    ("aAliasN: N", false),
    ("aMaybe: Maybe<number>", false),
    ("aOptAliasN?: N", false),
    ("aOptAlias?: ON", false),
    ("...aRestA: any[]", false),
    ("aLit: \"on\" | \"off\"", true),
    ("aAliasM: M", true),
    ("a12: 1 | 2", true),
    ("aBig: bigint", true),
    ("aDate: Date", true),
    ("aMap: Map<string, number>", true),
    ("aNum: number", true),
    ("aStr: string", true),
    ("...aRestN: number[]", true),
];

fn param_name(written: &str) -> &str {
    let w = written.trim_start_matches("...");
    let end = w.find([':', '?', ' ', '=']).unwrap_or(w.len());
    &w[..end]
}

fn source() -> String {
    let mut src = String::from(
        "type N = number | null\ntype M = \"on\" | \"off\"\ntype ON = number\ntype Maybe<T> = T | null\nconst lit = {\n  t: 1,\n",
    );
    for (i, (p, _)) in SLOTS.iter().enumerate() {
        src += &format!("  m{i}({p}) {{ return this.t }},\n");
    }
    src += "}\nconst x: any = lit\n";
    for i in 0..SLOTS.len() {
        src += &format!("console.log(x.m{i}())\n");
    }
    src
}

/// The lowered method whose user parameter is `name`, a defaulted one
/// carried as `__dflt_<name>`.
fn method<'m>(m: &'m Module, name: &str) -> &'m Function {
    let carried = format!("__dflt_{name}");
    (m.funcs.iter())
        .filter(|f| f.name.starts_with("__closure_") && !f.name.contains("$$"))
        .find(|f| {
            f.params.iter().any(|v| {
                let n = f.values[v.0 as usize].name.as_deref();
                n == Some(name) || n == Some(carried.as_str())
            })
        })
        .unwrap_or_else(|| panic!("no lowered method takes `{name}`"))
}

#[test]
fn a_twin_is_minted_exactly_where_the_adapter_hands_the_call_over() {
    let m = lower(&source());
    for (written, twin) in SLOTS {
        let f = method(&m, param_name(written));
        let user = (f.params.iter())
            .skip_while(|v| f.values[v.0 as usize].name.as_deref() != Some("__this"))
            .skip(1);
        let rest = written.starts_with("...");
        let adapter_hands_over = user
            .map(|v| f.values[v.0 as usize].ty)
            .any(|ty| ssa_lower::arg_slot_lossy(ty, &m.arr_layouts, rest));
        let minted = (m.funcs.iter()).any(|g| g.name == format!("{}$$anyws", f.name));
        assert_eq!(
            minted, adapter_hands_over,
            "`{written}` ({}): twin minted {minted}, adapter hands the call over {adapter_hands_over}",
            f.name
        );
        assert_eq!(
            minted, *twin,
            "`{written}` ({}): twin minted {minted}",
            f.name
        );
    }
}
