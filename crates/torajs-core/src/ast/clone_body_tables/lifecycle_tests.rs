use super::{drop_marks_from, move_marks};
use crate::ast::{Ast, Expr, ExprId, desugar_eval};
use crate::lexer::tokenize;
use crate::modules::{DEFAULT_CONDITIONS, resolve_imports};
use crate::parser::{parse, parse_into};

const MIXED: &str = "class A { [k()] = 3; static [s()] = 4; [m()]() {} }";
const LIVE_PREFIX: &str = "class X { prior = 0; [k()] = 1; static [s()] = 2; [m()]() {} }";
const SYNTAX_ERROR: &str = "class A { [k()] = 1; static [s()] = 2; } const bad =;";
const REDECLARATION: &str = "class A { [k()] = 1; static [s()] = 2; } let v; let v;";

fn parsed(source: &str) -> Ast {
    parse(source, &tokenize(source).unwrap()).unwrap()
}

fn append(ast: &mut Ast, source: &str) {
    parse_into(source, &tokenize(source).unwrap(), ast).unwrap();
}

fn assert_tables(ast: &Ast, expected: &Ast) {
    assert_eq!(ast.class_computed_keys, expected.class_computed_keys);
    assert_eq!(ast.class_computed_owner, expected.class_computed_owner);
    assert_eq!(
        ast.class_computed_instance_fields,
        expected.class_computed_instance_fields
    );
    assert_eq!(
        ast.class_computed_static_fields,
        expected.class_computed_static_fields
    );
    assert_eq!(
        ast.class_computed_static_field_pos,
        expected.class_computed_static_field_pos
    );
}

fn assert_live_prefix(ast: &Ast, prefix: &Ast) {
    assert_tables(ast, prefix);
    for &id in prefix.class_computed_keys.values() {
        assert_eq!(ast.get_expr(id), prefix.get_expr(id));
    }
    for &(_, _, id) in &prefix.class_computed_static_fields {
        assert_eq!(ast.get_expr(id), prefix.get_expr(id));
    }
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
fn l1_lifecycle_drop_suffix() {
    let mut ast = parsed(MIXED);
    let prefix = ast.clone();
    let first = ast.exprs.len();
    append(&mut ast, MIXED);
    assert_eq!(ast.class_computed_keys.len(), 6);
    for _ in 0..2 {
        drop_marks_from(&mut ast, first);
        assert_live_prefix(&ast, &prefix);
    }

    let mut ast = parsed(
        "let f = (x = eval('var arguments; class A{[k()]=1;}'),
                  y = eval('class A{[k()]=1;}'),
                  z = eval('var arguments; class A{[k()]=1;}')) => 1;",
    );
    ast.sloppy_script_goal = true;
    desugar_eval(&mut ast);
    assert_eq!(ast.next_computed_key, 9);
    assert_eq!(ast.class_computed_keys.len(), 3);
    assert_eq!(ast.class_computed_owner.len(), 3);
    assert_eq!(ast.class_computed_instance_fields.len(), 3);
    assert!(ast.class_computed_static_fields.is_empty());
    assert!(ast.class_computed_static_field_pos.is_empty());
    for number in 6..9 {
        assert_owner(&ast, "A", number, number + 1);
    }
}

#[test]
fn l1_lifecycle_drop_only_static() {
    let mut ast = Ast {
        class_computed_static_fields: vec![
            ("A".into(), "before".into(), ExprId(1)),
            ("A".into(), "after".into(), ExprId(3)),
        ],
        ..Ast::default()
    };
    drop_marks_from(&mut ast, 3);
    assert_eq!(
        ast.class_computed_static_fields,
        [("A".into(), "before".into(), ExprId(1))]
    );

    let mut ast = parsed("class A { static [k()] = 3; }");
    let prefix = ast.clone();
    let first = ast.exprs.len();
    append(&mut ast, MIXED);
    drop_marks_from(&mut ast, first);
    assert_live_prefix(&ast, &prefix);
}

#[test]
fn l1_lifecycle_move_source() {
    let mut ast = parsed(MIXED);
    let key = ("A".into(), "__ccm_0__".into());
    let key_expr = ast.class_computed_keys[&key];
    let static_init = ast.class_computed_static_fields[0].2;
    let key_destination = ast.add_expr(Expr::Bool(false));
    let static_destination = ast.add_expr(Expr::Bool(false));
    let mut expected = ast.clone();

    move_marks(&mut ast, key_expr, key_destination);
    expected.class_computed_keys.insert(key, key_destination);
    assert_tables(&ast, &expected);

    move_marks(&mut ast, static_init, static_destination);
    expected.class_computed_static_fields[0].2 = static_destination;
    assert_tables(&ast, &expected);
}

#[test]
fn l1_lifecycle_move_target() {
    for tail in ["y", "[('z','y')]"] {
        let mut ast = parsed(&format!(
            "class C {{ [eval(\"'x'\")] = 3; static {tail} = eval(\"4\"); }}
             console.log(new C().x, C.y);"
        ));
        let mut expected = ast.clone();
        let target = expected
            .class_computed_keys
            .remove(&("C".into(), "__ccm_0__".into()))
            .unwrap();
        let static_target = ast.class_computed_static_fields.first().map(|row| row.2);
        expected.class_computed_static_fields.clear();

        desugar_eval(&mut ast);
        assert_tables(&ast, &expected);
        assert!(matches!(ast.get_expr(target), Expr::String(s) if s.as_str() == Some("x")));
        if let Some(id) = static_target {
            assert_eq!(ast.get_expr(id), &Expr::Number(4.0));
        }
    }
}

fn capacities(ast: &Ast) -> [usize; 3] {
    [
        ast.class_computed_owner.capacity(),
        ast.class_computed_instance_fields.capacity(),
        ast.class_computed_static_field_pos.capacity(),
    ]
}

fn check_failed_fragments(initial: &Ast) {
    for (source, keys_per_eval) in [(SYNTAX_ERROR, 8), (REDECLARATION, 4)] {
        let eval = format!("eval(\"{source}\");");
        let mut previous = [0; 3];
        for count in [0, 32, 64] {
            let mut ast = initial.clone();
            for attempt in 1..=count {
                append(&mut ast, &eval);
                desugar_eval(&mut ast);
                assert_live_prefix(&ast, initial);
                assert_eq!(
                    ast.next_computed_key,
                    initial.next_computed_key + attempt * keys_per_eval
                );
            }
            if count == 64 {
                for (now, before) in capacities(&ast).into_iter().zip(previous) {
                    assert!(
                        now <= before,
                        "{source}: capacity grew from {before} to {now}"
                    );
                }
            }
            previous = capacities(&ast);

            let first = initial.next_computed_key + count * keys_per_eval;
            assert_eq!(ast.next_computed_key, first);
            append(&mut ast, MIXED);
            for number in first..first + 3 {
                assert_owner(&ast, "A", number, ast.next_class_decl_id);
            }
            assert_eq!(
                ast.class_computed_keys.len(),
                initial.class_computed_keys.len() + 3
            );
            assert_eq!(
                ast.class_computed_owner.len(),
                initial.class_computed_owner.len() + 3
            );
        }
    }
}

#[test]
fn l1_lifecycle_failed_repeated() {
    check_failed_fragments(&parsed(""));
}

#[test]
fn l1_lifecycle_retained_prefix() {
    let prefix = parsed(LIVE_PREFIX);
    check_failed_fragments(&prefix);
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let entry = dir.join("retained-prefix.ts");
    let mut resolved = Vec::new();
    for mut ast in [prefix.clone(), parsed(LIVE_PREFIX)] {
        append(&mut ast, "eval('class A { [k()] = 1; }');");
        resolve_imports(&mut ast, dir, Some(&entry), DEFAULT_CONDITIONS).unwrap();
        desugar_eval(&mut ast);
        assert_owner(&ast, "A", 4, 3);
        assert_eq!(ast.class_computed_keys.len(), 4);
        assert_eq!(ast.class_computed_owner.len(), 4);
        for (row, &id) in &prefix.class_computed_keys {
            assert_eq!(ast.class_computed_keys[row], id);
            assert_eq!(ast.get_expr(id), prefix.get_expr(id));
            assert_eq!(ast.class_computed_owner[&row.1], [1]);
        }
        assert_eq!(ast.class_computed_instance_fields.len(), 2);
        assert_eq!(
            ast.class_computed_instance_fields[0],
            prefix.class_computed_instance_fields[0]
        );
        assert_eq!(
            ast.class_computed_static_fields,
            prefix.class_computed_static_fields
        );
        assert_eq!(
            ast.class_computed_static_field_pos,
            prefix.class_computed_static_field_pos
        );
        resolved.push(ast);
    }
    assert_eq!(resolved[0], resolved[1]);
}
