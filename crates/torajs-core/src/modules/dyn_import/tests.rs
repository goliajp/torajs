use crate::ast::Expr;
use crate::modules::{DEFAULT_CONDITIONS, resolve_imports};

const MARKER: &str = "json-candidate-marker";

/// Link an entry `src` beside `cand.ts` and a `data.json` holding
/// [`MARKER`]; answers whether the document was read into the
/// compile closure and whether its value reached the arena.
fn json_loaded(tag: &str, src: &str) -> (bool, bool) {
    let dir = std::env::temp_dir().join(format!("torajs-dyn-json-{tag}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("cand.ts"), "export const v = 1;\n").unwrap();
    std::fs::write(dir.join("data.json"), format!("[\"{MARKER}\"]")).unwrap();
    let entry = dir.join("main.ts");
    std::fs::write(&entry, src).unwrap();
    let tokens = crate::lexer::tokenize(src).expect("tokenize");
    let mut ast = crate::parser::parse(src, &tokens).expect("parse");
    let closure = resolve_imports(&mut ast, &dir, Some(&entry), DEFAULT_CONDITIONS).unwrap();
    std::fs::remove_dir_all(&dir).unwrap();
    let read = closure
        .iter()
        .any(|(p, _)| p.file_name().is_some_and(|n| n == "data.json"));
    let lowered = ast
        .exprs
        .iter()
        .any(|e| matches!(e, Expr::String(s) if s.as_str() == Some(MARKER)));
    (read, lowered)
}

#[test]
fn an_import_call_specifier_loads_its_json_module() {
    let src = "import(\"./data.json\").then((m: any) => console.log(m.default));\n";
    assert_eq!(json_loaded("call", src), (true, true));
}

#[test]
fn a_json_path_outside_an_import_call_is_no_candidate() {
    let src = "import(\"./cand.ts\");\nconst p: string = \"./data.json\";\nconsole.log(p);\n";
    assert_eq!(json_loaded("other", src), (false, false));
    // the same spelling as an import() specifier still loads it
    let src = "const p: string = \"./data.json\";\nimport(\"./data.json\");\nconsole.log(p);\n";
    assert_eq!(json_loaded("both", src), (true, true));
}
