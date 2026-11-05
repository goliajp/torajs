use crate::ast::Expr;
use crate::modules::{DEFAULT_CONDITIONS, resolve_imports};

/// Each initializing write of a module linked from `main` beside an
/// awaiting `t.ts`, as (target, value, the binding's own initializer).
fn init_writes(tag: &str, t: &str, main: &str) -> Vec<(String, u32, Option<u32>)> {
    let dir = std::env::temp_dir().join(format!("torajs-alias-{tag}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("t.ts"), t).unwrap();
    let entry = dir.join("main.ts");
    std::fs::write(&entry, main).unwrap();
    let tokens = crate::lexer::tokenize(main).expect("tokenize");
    let mut ast = crate::parser::parse(main, &tokens).expect("parse");
    resolve_imports(&mut ast, &dir, Some(&entry), DEFAULT_CONDITIONS).unwrap();
    std::fs::remove_dir_all(&dir).unwrap();
    let mut out: Vec<(String, u32, Option<u32>)> = (ast.init_writes.iter())
        .map(|w| match ast.get_expr(*w) {
            Expr::Assign { target, value } => match ast.get_expr(*target) {
                Expr::Ident(n) => (n.clone(), value.0, ast.deferred_inits.get(n).map(|e| e.0)),
                other => panic!("an initializing write targets {other:?}"),
            },
            other => panic!("an initializing write is {other:?}"),
        })
        .collect();
    out.sort();
    out
}

#[test]
fn a_repeat_requests_alias_keeps_its_own_initializing_write() {
    let t = "await 1;\nexport const y = await 39;\nexport const x = await \"named\";\n";
    let main = "import { y } from \"./t.ts\";\nimport { x } from \"./t.ts\";\nconsole.log(x, y);\n";
    let writes = init_writes("repeat", t, main);
    assert!(!writes.is_empty());
    for (name, value, own) in &writes {
        assert_eq!(Some(*value), *own, "`{name}`: {writes:?}");
    }
    let names: Vec<&str> = writes.iter().map(|w| w.0.as_str()).collect();
    let mut once = names.clone();
    once.dedup();
    assert_eq!(names, once, "a binding written twice: {writes:?}");
}
