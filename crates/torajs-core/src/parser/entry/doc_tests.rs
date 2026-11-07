use super::*;
use crate::lexer::tokenize;

const SRC: &str = "/** adds */\nexport function add(a: number, b: number): number {\n  return a + b;\n}\n\
                   interface Shape { area(): number }\n// plain\nconst k = 1;\n\
                   export type Id = string;\nexport { k as kk };\n";

fn tables(doc: bool) -> (Ast, DocOut) {
    let tokens = tokenize(SRC).expect("tokenize");
    let mut ast = Ast::default();
    let goal = Goal {
        doc,
        ..Goal::NESTED
    };
    let (_, t) = parse_goal_tables(SRC, &tokens, &mut ast, goal).expect("parse");
    (ast, t)
}

#[test]
fn compile_parse_fills_no_tables() {
    let (_, t) = tables(false);
    assert!(t.is_none());
}

#[test]
fn doc_parse_has_one_gap_per_top_level_statement() {
    let (ast, t) = tables(true);
    let t = t.expect("doc tables");
    assert_eq!(t.stmt_gaps.len(), 5);
    assert_eq!(t.stmt_gaps.len(), ast.stmts.len());
    let first = t.stmt_gaps[0];
    assert_eq!(first.stmt, 0);
    assert_eq!(
        &SRC[first.gap_start as usize..first.start as usize],
        "/** adds */\n"
    );
    assert!(SRC[first.start as usize..first.end as usize].starts_with("export function add"));
    assert!(SRC[first.start as usize..first.end as usize].ends_with('}'));
    let k = t.stmt_gaps[2];
    assert_eq!(&SRC[k.gap_start as usize..k.start as usize], "\n// plain\n");
}

#[test]
fn doc_parse_reads_the_same_statements_as_a_compile_parse() {
    let tokens = tokenize(SRC).expect("tokenize");
    let (ast, t) = parse_program_doc(SRC, &tokens, false, Dialect::Ts).expect("parse");
    assert_eq!(t.stmt_gaps.len(), ast.stmts.len());
    let plain = parse_program(SRC, &tokens, false, Dialect::Ts).expect("parse");
    assert_eq!(plain.stmts.len(), ast.stmts.len());
}
