//! A `constructor` read that may hand out the Function constructor
//! (`ast::dynamic_code::constructor_reaches_code`): which reads count,
//! and that one gives up the whole-program proofs.

use torajs_core::{check, ssa_lower};

use crate::value_class_census_tests::{BASE, desugared};

fn reaches(src: &str) -> bool {
    let artifacts = check::check_with_arity(&desugared(src)).expect("fixture checks");
    ssa_lower::constructor_reaches_code(&artifacts)
}

#[test]
fn a_function_constructor_kept_in_a_binding_counts() {
    assert!(reaches(
        "const F = (function () {}).constructor\nconsole.log(typeof F)\n"
    ));
}

#[test]
fn a_computed_constructor_key_on_any_counts() {
    assert!(reaches(
        "const g: any = (x: number) => x\nconst G = g[\"constructor\"]\nconsole.log(G === g)\n"
    ));
}

#[test]
fn a_caught_errors_constructor_name_does_not() {
    assert!(!reaches(
        "try { throw new Error(\"x\") } catch (e) { console.log(e.constructor.name) }\n"
    ));
}

#[test]
fn comparing_testing_and_typeof_do_not() {
    assert!(!reaches(
        "const f = function () {}\n\
         console.log(f.constructor === Object, typeof f.constructor, !f.constructor)\n"
    ));
}

/// `==` may call the constructor's `valueOf` or `toString`, user code
/// that can keep it.
#[test]
fn a_loose_comparison_counts() {
    assert!(reaches(
        "const f = function () {}\nconsole.log(f.constructor == null, f.constructor != undefined)\n"
    ));
}

/// The guard the dynamic `require` helper writes (`modules::cjs`).
#[test]
fn testing_it_before_reading_its_name_does_not() {
    assert!(!reaches(
        "function f(v: any): string {\n\
         if (v.constructor && v.constructor.name) { return v.constructor.name }\n\
         return v.constructor ? \"x\" : \"y\"\n}\n\
         console.log(f({}))\n"
    ));
}

/// `||` answers its left operand when that is truthy.
#[test]
fn a_constructor_or_a_default_counts() {
    assert!(reaches(
        "const f = function () {}\nconst C = f.constructor || null\nconsole.log(typeof C)\n"
    ));
}

#[test]
fn a_primitives_constructor_does_not() {
    assert!(!reaches(
        "const C = \"s\".constructor\nconsole.log(C === String)\n"
    ));
}

#[test]
fn a_class_constructor_declaration_does_not() {
    assert!(!reaches(
        "class P { x: number\n constructor(x: number) { this.x = x } }\nconsole.log(new P(1).x)\n"
    ));
}

/// The array head proof gives up, and the value-class census with it.
#[test]
fn a_read_that_counts_gives_up_the_array_head_proof() {
    let tail = "const F = (function () {}).constructor\nconsole.log(typeof F)\n";
    let src = BASE.replace("TAIL", tail);
    let artifacts = check::check_with_arity(&desugared(&src)).expect("fixture checks");
    let verdicts = ssa_lower::value_class_verdicts(&artifacts);
    let token = verdicts.iter().find(|(c, _)| c == "Token");
    assert!(
        matches!(token, Some((_, Some(r))) if r.contains("an array head may move")),
        "{verdicts:?}"
    );
    let base = BASE.replace("TAIL", "");
    let artifacts = check::check_with_arity(&desugared(&base)).expect("fixture checks");
    assert!(!ssa_lower::constructor_reaches_code(&artifacts));
}
