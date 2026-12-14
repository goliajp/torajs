use torajs_codegen::isa::{Arm64, Isa};

use super::{DynamicError, FnKind, lower_dynamic, source_text};

fn lower(params: &[&str], body: &str) -> Result<super::DynamicUnit, DynamicError> {
    lower_dynamic(FnKind::Plain, params, body, 0, 0, Arm64::FACTS)
}

fn is_syntax(r: Result<super::DynamicUnit, DynamicError>) -> bool {
    matches!(r, Err(DynamicError::Syntax(_)))
}

#[test]
fn source_text_plain() {
    assert_eq!(
        source_text(FnKind::Plain, &["a", "b"], "return a+b"),
        "function anonymous(a,b\n) {\nreturn a+b\n}"
    );
}

#[test]
fn source_text_kinds() {
    let head = |k| source_text(k, &[], "");
    assert!(head(FnKind::Plain).starts_with("function anonymous("));
    assert!(head(FnKind::Generator).starts_with("function* anonymous("));
    assert!(head(FnKind::Async).starts_with("async function anonymous("));
    assert!(head(FnKind::AsyncGenerator).starts_with("async function* anonymous("));
}

#[test]
fn params_split_across_arguments() {
    let joined = lower(&["a,b", "c"], "return a").expect("compiles");
    let apart = lower(&["a", "b", "c"], "return a").expect("compiles");
    assert_eq!((joined.param_count, apart.param_count), (3, 3));
}

#[test]
fn body_syntax_error() {
    assert!(is_syntax(lower(&[], "return ]")));
}

#[test]
fn params_cannot_close_the_list() {
    assert!(is_syntax(lower(&["a) { return 1; } function g("], "")));
}

#[test]
fn comment_cannot_span_params_and_body() {
    assert!(is_syntax(lower(&["a", "b /*"], "*/ return a")));
}

#[test]
fn lowers_to_one_entry() {
    let unit = lower(&["a", "b"], "return a+b").expect("compiles");
    let entries = &unit.module.unit_entries;
    assert_eq!(entries.len(), 1);
    assert!(unit.module.kept_fns.contains(&entries[0]));
}
