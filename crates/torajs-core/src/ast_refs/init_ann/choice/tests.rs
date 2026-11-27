use super::{cell_choice_fn_canon, choice_of_unlike_cells};
use crate::ast::{Ast, ExprId, Stmt};

fn ast_of(src: &str) -> Ast {
    let tokens = crate::lexer::tokenize(src).expect("lexes");
    let mut ast = crate::parser::parse(src, &tokens).expect("parses");
    crate::ast::desugar_classes(&mut ast);
    crate::ast::lift_arrow_fns(&mut ast);
    ast
}

fn init_of(ast: &Ast, n: &str) -> ExprId {
    (ast.stmts.iter())
        .find_map(|s| match s {
            Stmt::LetDecl { name, init, .. } if name == n => Some(*init),
            _ => None,
        })
        .expect("binds the name")
}

const NUM: &str = "__fn(number)->(number)";

/// The spelling the choice bound to `f` answers, through the canon
/// entry and through the alias entry the six consumers ask.
fn canon(bind: &str) -> Option<String> {
    let ast = ast_of(&format!("const c = process.argv.length < 99;\n{bind}\n"));
    let init = init_of(&ast, "f");
    let got = cell_choice_fn_canon(&ast, init);
    assert_eq!(crate::ast_refs::closure_alias_fn_canon(&ast, init), got);
    got
}

#[test]
fn a_conditional_of_like_closures_spells_their_signature() {
    let bind = "const f = c ? (x: number): number => x : (y: number): number => y;";
    assert_eq!(canon(bind).as_deref(), Some(NUM));
}

#[test]
fn a_comma_spells_its_right_operand() {
    let bind = "const f = (0, (x: number): number => x);";
    assert_eq!(canon(bind).as_deref(), Some(NUM));
}

#[test]
fn bindings_holding_like_closures_spell_their_signature() {
    let bind = "const a = (x: number): number => x;\n\
                const b = (y: number): number => y;\nconst f = c ? a : b;";
    assert_eq!(canon(bind).as_deref(), Some(NUM));
}

#[test]
fn an_element_of_an_array_literal_spells_the_elements_signature() {
    let bind = "const f = [(x: number): number => x, (y: number): number => y][0];";
    assert_eq!(canon(bind).as_deref(), Some(NUM));
    assert_eq!(canon("const f = [][0];"), None);
}

#[test]
fn a_field_of_an_object_literal_spells_that_fields_signature() {
    let bind = "const f = ({ k: (x: number): number => x, j: 1 }).k;";
    assert_eq!(canon(bind).as_deref(), Some(NUM));
    assert_eq!(
        canon("const f = ({ k: (x: number): number => x }).j;"),
        None
    );
}

#[test]
fn unlike_signatures_spell_nothing_and_are_a_union_of_cells() {
    let src = "const c = process.argv.length < 99;\n\
               const f = c ? (x: number): number => x : (s: string): string => s;\n";
    let ast = ast_of(src);
    let init = init_of(&ast, "f");
    assert_eq!(cell_choice_fn_canon(&ast, init), None);
    assert!(choice_of_unlike_cells(&ast, init));
}

#[test]
fn a_like_choice_is_no_union_and_a_non_function_leaf_is_neither() {
    let src = "const c = process.argv.length < 99;\n\
               const f = c ? (x: number): number => x : (y: number): number => y;\n\
               const g = c ? (x: number): number => x : 1;\n";
    let ast = ast_of(src);
    assert!(!choice_of_unlike_cells(&ast, init_of(&ast, "f")));
    let g = init_of(&ast, "g");
    assert_eq!(cell_choice_fn_canon(&ast, g), None);
    assert!(!choice_of_unlike_cells(&ast, g));
}

#[test]
fn an_assertion_is_not_split() {
    let bind = "const a = (x: number): number => x;\nconst f = (c ? a : a) as any;";
    assert_eq!(canon(bind), None);
}

#[test]
fn a_self_referring_choice_spells_nothing() {
    let src = "const c = process.argv.length < 99;\n\
               const a = (x: number): number => x;\nlet f = c ? a : f;\n";
    let ast = ast_of(src);
    assert_eq!(cell_choice_fn_canon(&ast, init_of(&ast, "f")), None);
}
