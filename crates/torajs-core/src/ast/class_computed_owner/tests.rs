use super::*;
use crate::ast::clone_body::BodyCloner;
use crate::ast::desugar_eval;
use crate::lexer::tokenize;
use crate::parser::{parse, parse_into};

const MIX: &str = "class A {
    prior = 0;
    [(console.log('instance'), 'i')] = 11;
    static [(console.log('static'), 's')] = 4;
    [(console.log('method'), 'm')]() {}
}";

fn class_id(stmt: &Stmt) -> u32 {
    let Stmt::ClassDecl { decl_id, .. } = stmt else {
        panic!("expected a class declaration");
    };
    *decl_id
}

fn copy(ast: &mut Ast, source: &Stmt) -> Stmt {
    BodyCloner::new(ast)
        .clone_stmts(std::slice::from_ref(source))
        .remove(0)
}

fn assert_rows_preserved(ast: &Ast, before: &Ast) {
    assert_eq!(ast.class_computed_keys, before.class_computed_keys);
    assert_eq!(
        ast.class_computed_instance_fields,
        before.class_computed_instance_fields
    );
    assert_eq!(
        ast.class_computed_static_fields,
        before.class_computed_static_fields
    );
    assert_eq!(
        ast.class_computed_static_field_pos,
        before.class_computed_static_field_pos
    );
    for &expr in ast.class_computed_keys.values() {
        assert_eq!(ast.get_expr(expr), before.get_expr(expr));
    }
    for &(_, _, expr) in &ast.class_computed_static_fields {
        assert_eq!(ast.get_expr(expr), before.get_expr(expr));
    }
}

fn assert_owners(ast: &Ast, expected: &[u32]) {
    assert_eq!(ast.class_computed_owner.len(), 3);
    for sentinel in ["__ccm_0__", "__ccm_1__", "__ccm_2__"] {
        assert_eq!(ast.class_computed_owner[sentinel], expected);
    }
}

fn check_shared_retirement(order: &[usize]) {
    let mut ast = parse_fixture(MIX);
    let before = ast.clone();
    let mut declarations = vec![ast.stmts[0].clone()];
    for _ in 1..order.len() {
        declarations.push(copy(&mut ast, declarations.last().unwrap()));
    }

    let mut live: Vec<_> = declarations.iter().map(class_id).collect();
    assert_eq!(live, (1..=order.len() as u32).collect::<Vec<_>>());
    assert_eq!(ast.class_computed_keys.len(), 3);
    assert_eq!(ast.class_computed_instance_fields.len(), 1);
    assert_eq!(ast.class_computed_static_fields.len(), 1);
    assert_eq!(ast.class_computed_static_field_pos.len(), 1);
    assert_owners(&ast, &live);

    for &index in order {
        let discarded = &declarations[index];
        retire_shapes(&mut ast, std::slice::from_ref(discarded));
        live.retain(|id| *id != class_id(discarded));
        if !live.is_empty() {
            assert_owners(&ast, &live);
            assert_rows_preserved(&ast, &before);
        }
    }

    assert!(ast.class_computed_owner.is_empty());
    assert!(ast.class_computed_keys.is_empty());
    assert!(ast.class_computed_instance_fields.is_empty());
    assert!(ast.class_computed_static_fields.is_empty());
    assert!(ast.class_computed_static_field_pos.is_empty());
    assert_eq!(ast.next_computed_key, 3);
    let next = "class X { [next()] = 0; }";
    parse_into(next, &tokenize(next).unwrap(), &mut ast).unwrap();
    assert!(
        ast.class_computed_keys
            .contains_key(&("X".into(), "__ccm_3__".into()))
    );
    assert_eq!(
        ast.class_computed_owner["__ccm_3__"],
        [class_id(ast.stmts.last().unwrap())]
    );
}

#[test]
fn l1_lifecycle_source_first() {
    check_shared_retirement(&[0, 1]);
}

#[test]
fn l1_lifecycle_copy_first() {
    check_shared_retirement(&[1, 0]);
}

#[test]
fn l1_lifecycle_second_generation() {
    check_shared_retirement(&[1, 0, 2]);
}

#[test]
fn l1_lifecycle_repeated() {
    let mut ast = parse_fixture(MIX);
    let before = ast.clone();
    parse_into(MIX, &tokenize(MIX).unwrap(), &mut ast).unwrap();
    let discarded = ast.stmts.last().unwrap().clone();

    retire_shapes(&mut ast, std::slice::from_ref(&discarded));
    assert_owners(&ast, &[class_id(&ast.stmts[0])]);
    assert_rows_preserved(&ast, &before);

    let remaining = ast.clone();
    retire_shapes(&mut ast, std::slice::from_ref(&discarded));
    retire_shapes(&mut ast, &[]);
    assert_eq!(ast, remaining);
}
fn parse_fixture(source: &str) -> Ast {
    parse(source, &tokenize(source).unwrap()).unwrap()
}

fn append(ast: &mut Ast, source: &str) {
    parse_into(source, &tokenize(source).unwrap(), ast).unwrap();
}

fn counts(ast: &Ast) -> [usize; 6] {
    [
        ast.class_computed_keys.len(),
        ast.class_computed_owner.len(),
        ast.class_computed_owner.values().map(Vec::len).sum(),
        ast.class_computed_instance_fields.len(),
        ast.class_computed_static_fields.len(),
        ast.class_computed_static_field_pos.len(),
    ]
}

fn assert_owner(ast: &Ast, class: &str, number: u32, decl_id: u32) {
    let key = format!("__ccm_{number}__");
    assert!(
        ast.class_computed_keys
            .contains_key(&(class.into(), key.clone()))
    );
    assert_eq!(ast.class_computed_owner[&key], [decl_id]);
}

#[test]
fn l1_lifecycle_retry() {
    let syntax = "class A { [k()] = 1; } const bad =;";
    let redeclared = "class A { [k()] = 1; static [s()] = 2; } let v; let v;";
    let valid = "class A { [k()] = 1; }";
    let second = "class B { [v()] = 3; }";
    let mixed = MIX.replacen("class A", "class B", 1);

    let mut ast = Ast::default();
    assert!(parse_into(syntax, &tokenize(syntax).unwrap(), &mut ast).is_err());
    assert_owner(&ast, "A", 0, 1);
    append(&mut ast, second);
    assert_owner(&ast, "B", 1, 2);

    for (source, next) in [(syntax, 4), (redeclared, 4), (valid, 2)] {
        let mut ast = parse_fixture(&format!("eval('{source}');"));
        desugar_eval(&mut ast);
        if source == valid {
            assert_eq!(counts(&ast), [1, 1, 1, 1, 0, 0]);
            assert_owner(&ast, "A", 1, 2);
        } else {
            assert_eq!(counts(&ast), [0; 6]);
        }
        let mut cloned = ast.clone();
        for ast in [&mut ast, &mut cloned] {
            append(ast, second);
            assert_owner(ast, "B", next, ast.next_class_decl_id);
        }
        assert_eq!(ast, cloned);
    }

    let mut ast = parse_fixture(&format!(
        "eval('{syntax}'); eval('{redeclared}'); eval('{valid}');"
    ));
    desugar_eval(&mut ast);
    assert_owner(&ast, "A", 9, 8);
    append(&mut ast, &mixed);
    for number in 10..13 {
        assert_owner(&ast, "B", number, 9);
    }
    let snapshot = ast.clone();
    let broken = "const x = `${1+}`;";
    assert!(parse_into(broken, &tokenize(broken).unwrap(), &mut ast).is_err());
    assert_eq!(counts(&ast), [0; 6]);
    assert_owner(&parse_fixture(&mixed), "B", 0, 1);
    let mut restored = snapshot.clone();
    append(&mut restored, second);
    assert_owner(&restored, "B", 13, 10);
    assert_eq!(snapshot.next_computed_key, 13);
}
