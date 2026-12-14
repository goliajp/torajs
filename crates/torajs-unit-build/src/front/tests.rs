use std::collections::{BTreeSet, HashSet};

use torajs_codegen::isa::{Arm64, Isa};
use torajs_core::ast::Stmt;
use torajs_core::dialect::Dialect;
use torajs_core::{lexer, ssa_lower};
use torajs_link::phase_timer::PhaseTimer;

use super::{Front, check_settled, settle_shells};

/// A program whose lowering emits a run-time address lookup while
/// `pick` and `pickU` have no shell.
const LOOKUP: &str = include_str!("../../../../conformance/cases/fn-value-dynamic-null-001.ts");
/// Reads the address of the any-widened clone of a generic function
/// (`idn$$anywv`).
const CLONE: &str = r#"
type N = { n: number };
let q: N | null = { n: 1 };
function nullQ(): boolean { q = null; return true }
function run(label: string, t: () => void): void {
  try { t() } catch (e) { console.log(label, (e as Error).constructor.name) }
  q = { n: 1 };
}
function idn<T>(x: T, y: N): number { return y.n }
const g = idn;
run("value", () => { if (q !== null && nullQ()) console.log(g(1, q)) });
console.log(g(1, { n: 3 }), idn("s", { n: 5 }));
"#;

/// What compiling `src` through the driver loop still asks for, every
/// name in `withheld` kept from the check whatever the loop asks, and
/// every shell the last check declared.
fn settle(src: &str, withheld: &[&str]) -> (BTreeSet<String>, BTreeSet<String>) {
    let jsx = torajs_core::ast::JsxConfig::default();
    let front = Front {
        target: None,
        conditions: &[],
        jsx,
        test_patterns: &Default::default(),
        error_unit: None,
        paths_beside_executable: false,
        compiles_strings: false,
    };
    let tokens = lexer::tokenize_as(src, false, Dialect::Ts).expect("the source lexes");
    let mut twins = HashSet::new();
    let mut t = PhaseTimer::start(0);
    let settled = settle_shells(|shells| {
        let given: BTreeSet<String> = (shells.iter())
            .filter(|n| !withheld.contains(&n.as_str()))
            .cloned()
            .collect();
        let pair = (&mut twins, &given);
        let (ast, artifacts, _) = check_settled(
            "-",
            src,
            &tokens,
            (false, None),
            pair,
            &front,
            (None, &mut t),
        )?;
        let module = ssa_lower::lower_with_arity(&ast, &artifacts, Arm64::FACTS);
        let shells: BTreeSet<String> = (artifacts.5.mono_ast.stmts.iter())
            .filter_map(|s| match s {
                Stmt::FnDecl { name, .. } if name.starts_with("__forward_") => Some(name.clone()),
                _ => None,
            })
            .collect();
        Ok((shells, module.shell_requests))
    });
    let (shells, missing) = settled.unwrap_or_else(|_| panic!("the source compiles"));
    (missing, shells)
}

#[test]
fn a_lookup_with_its_shells_minted_asks_for_nothing_more() {
    let (missing, shells) = settle(LOOKUP, &[]);
    assert_eq!(missing, BTreeSet::new());
    assert!(shells.contains("__forward_pick") && shells.contains("__forward_pickU"));
}

#[test]
fn a_requested_name_the_mint_skips_is_listed_missing() {
    let (missing, shells) = settle(LOOKUP, &["pick"]);
    assert_eq!(missing, BTreeSet::from(["pick".to_string()]));
    assert!(!shells.contains("__forward_pick") && shells.contains("__forward_pickU"));
}

#[test]
fn a_requested_any_widened_clone_is_listed_missing() {
    let src = format!("{LOOKUP}\n{CLONE}");
    let (missing, shells) = settle(&src, &[]);
    assert!(missing.contains("idn$$anywv"), "missing: {missing:?}");
    assert!(
        missing.iter().all(|n| n.contains("$$anywv")),
        "missing: {missing:?}"
    );
    assert!(!shells.contains("__forward_idn$$anywv"));
    assert!(shells.contains("__forward_pick"));
}

#[test]
fn compiles_strings_reaches_the_ast() {
    let src = "console.log(1);\n";
    let tokens = lexer::tokenize_as(src, false, Dialect::Ts).expect("the source lexes");
    for compiles_strings in [true, false] {
        let front = Front {
            target: None,
            conditions: &[],
            jsx: torajs_core::ast::JsxConfig::default(),
            test_patterns: &Default::default(),
            error_unit: None,
            paths_beside_executable: false,
            compiles_strings,
        };
        let mut t = PhaseTimer::start(0);
        let checked = check_settled(
            "-",
            src,
            &tokens,
            (false, None),
            (&mut HashSet::new(), &BTreeSet::new()),
            &front,
            (None, &mut t),
        );
        let Ok((ast, artifacts, _)) = checked else {
            panic!("the source compiles")
        };
        assert_eq!(ast.compiles_strings, compiles_strings);
        assert_eq!(artifacts.5.mono_ast.compiles_strings, compiles_strings);
    }
}
