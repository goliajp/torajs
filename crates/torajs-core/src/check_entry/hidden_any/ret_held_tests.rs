//! Which declared returns a round may respell to hold what they return.

use super::retypable::ObjectTypes;
use crate::ast::Stmt;

/// `ret_held` of each function's declared return, by function name, as
/// the parser spells the annotation.
fn ret_held(decls: &str) -> Vec<(String, bool)> {
    let src = format!("class Shape {{ w: number = 0; }}\n{decls}");
    let tokens = crate::lexer::tokenize(&src).expect("lex");
    let mut ast = crate::parser::parse(&src, &tokens).expect("parse");
    // the object types of a program are its classes once desugared
    crate::ast::desugar_classes(&mut ast);
    let objects = ObjectTypes::of(&ast);
    let mut out = Vec::new();
    crate::ast::walk_stmts(&ast.stmts, &mut |s| {
        if let Stmt::FnDecl {
            name,
            return_type: Some(rt),
            ..
        } = s
            && !name.starts_with("__")
        {
            out.push((name.clone(), objects.ret_held(rt)));
        }
    });
    out
}

#[test]
fn a_return_of_an_object_or_heap_type_or_an_array_of_one_is_respelled() {
    let held = [
        "Shape",
        "Shape[]",
        "Shape[][]",
        "(Shape | null)[]",
        "Map<string, number>",
        "Map<string, number>[]",
        "(Map<string, number> | undefined)[]",
        "Map<string, number>[] | null",
        "Array<Set<string>>",
        "number",
        "string",
        "boolean",
        // an array of promises holds an any element as a binding does
        "Promise<number>[]",
    ];
    let kept = ["Promise<Shape>", "number[]", "string[]"];
    let decls: String = (held.iter().chain(&kept).enumerate())
        .map(|(i, t)| format!("function f{i}(): {t} {{ return undefined as any; }}\n"))
        .collect();
    let got = ret_held(&decls);
    assert_eq!(got.len(), held.len() + kept.len());
    for (i, (name, h)) in got.iter().enumerate() {
        let t = held.iter().chain(&kept).nth(i).expect("a spelling");
        assert_eq!(
            (name.as_str(), *h),
            (format!("f{i}").as_str(), i < held.len()),
            "{t}"
        );
    }
}
