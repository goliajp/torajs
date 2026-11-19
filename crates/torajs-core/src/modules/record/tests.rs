use std::path::{Path, PathBuf};

use super::{ModuleForm, ModuleRecord, ModuleTable, Phase, RequestKind};
use crate::modules::{DEFAULT_CONDITIONS, resolve_imports};

/// The table `resolve_imports` builds for the entry `main` beside
/// `files`, written to a directory of their own.
fn table(tag: &str, main: &str, files: &[(&str, &str)]) -> (ModuleTable, PathBuf) {
    let dir = std::env::temp_dir().join(format!("torajs-record-{tag}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    for (name, src) in files {
        std::fs::write(dir.join(name), src).unwrap();
    }
    let entry = dir.join("main.ts");
    std::fs::write(&entry, main).unwrap();
    let tokens = crate::lexer::tokenize(main).expect("tokenize");
    let mut ast = crate::parser::parse(main, &tokens).expect("parse");
    ast.modules = Some(ModuleTable::default());
    resolve_imports(&mut ast, &dir, Some(&entry), DEFAULT_CONDITIONS).unwrap();
    let dir = dir.canonicalize().unwrap();
    std::fs::remove_dir_all(&dir).unwrap();
    (ast.modules.expect("asked for"), dir)
}

fn record<'a>(t: &'a ModuleTable, dir: &Path, name: &str) -> &'a ModuleRecord {
    let path = dir.join(name);
    (t.records.iter())
        .find(|r| r.path == path)
        .unwrap_or_else(|| panic!("no record for {name}"))
}

fn index(t: &ModuleTable, dir: &Path, name: &str) -> u32 {
    let path = dir.join(name);
    t.records.iter().position(|r| r.path == path).unwrap() as u32
}

#[test]
fn no_table_is_built_unless_asked_for() {
    let src = "import { v } from \"./never-read.ts\";\n";
    let tokens = crate::lexer::tokenize(src).expect("tokenize");
    let mut ast = crate::parser::parse(src, &tokens).expect("parse");
    let dir = std::env::temp_dir().join(format!("torajs-record-none-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("never-read.ts"), "export const v = 1;\n").unwrap();
    resolve_imports(&mut ast, &dir, None, DEFAULT_CONDITIONS).unwrap();
    std::fs::remove_dir_all(&dir).unwrap();
    assert!(ast.modules.is_none());
}

#[test]
fn each_module_records_its_requests_and_entries() {
    let main = "import d, { a as x } from \"./a.ts\";\nimport * as ns from \"./b.ts\";\n\
                export { x, ns as space };\nconsole.log(d, x, ns);\n";
    let a = "export default 1;\nexport const a = 2;\nexport * from \"./c.ts\";\n\
             export * as cs from \"./c.ts\";\nexport { c as see } from \"./c.ts\";\n";
    let files = [
        ("a.ts", a),
        ("b.ts", "export function f() {}\n"),
        ("c.ts", "export const c = 3;\n"),
    ];
    let (t, dir) = table("entries", main, &files);
    assert_eq!(t.records.len(), 4);
    let m = &t.records[0];
    assert_eq!(m.path, dir.join("main.ts"));
    let specs: Vec<_> = (m.requested.iter())
        .map(|q| q.specifier.as_deref())
        .collect();
    assert_eq!(specs, [Some("./a.ts"), Some("./b.ts")]);
    assert_eq!(m.requested[1].resolved, Some(dir.join("b.ts")));
    let imports: Vec<_> = (m.imports.iter())
        .map(|i| (i.request, i.import_name.as_deref(), i.local.as_str()))
        .collect();
    assert_eq!(
        imports,
        [
            (0, Some("default"), "d"),
            (0, Some("a"), "x"),
            (1, None, "ns")
        ]
    );
    // an exported import binding is an indirect export, unless it is a
    // namespace object
    let indirect: Vec<_> = (m.indirect_exports.iter())
        .map(|e| (e.export_name.as_str(), e.request, e.import_name.as_deref()))
        .collect();
    assert_eq!(indirect, [("x", 0, Some("a"))]);
    let local: Vec<_> = (m.local_exports.iter())
        .map(|e| (e.export_name.as_str(), e.local.as_str()))
        .collect();
    assert_eq!(local, [("space", "ns")]);
    let a = record(&t, &dir, "a.ts");
    assert_eq!(
        a.requested.len(),
        1,
        "one request however often it is named"
    );
    assert_eq!(a.star_exports, [0]);
    let local: Vec<_> = (a.local_exports.iter())
        .map(|e| (e.export_name.as_str(), e.local.as_str()))
        .collect();
    assert_eq!(local, [("default", "*default*"), ("a", "a")]);
    let indirect: Vec<_> = (a.indirect_exports.iter())
        .map(|e| (e.export_name.as_str(), e.import_name.as_deref()))
        .collect();
    assert_eq!(indirect, [("cs", None), ("see", Some("c"))]);
}

#[test]
fn deferred_dynamic_and_awaiting_modules() {
    let main = "import defer * as d from \"./d.ts\";\nimport \"./lib.ts\";\nconsole.log(d.v);\n";
    let lib = "await null;\nexport const load = () => import(\"./x.ts\");\n\
               export const any = (p: string) => import(p);\n\
               export const again = (p: string) => import(p + \".ts\");\n";
    let files = [
        ("d.ts", "export const v = 1;\n"),
        ("lib.ts", lib),
        ("x.ts", "export const v = 2;\n"),
    ];
    let (t, dir) = table("dyn", main, &files);
    let m = &t.records[0];
    assert_eq!(m.requested[0].phase, Phase::Defer);
    assert_eq!(m.requested[1].phase, Phase::Evaluation);
    assert!(!m.has_tla);
    let lib = record(&t, &dir, "lib.ts");
    assert!(lib.has_tla);
    let dynamic: Vec<_> = (lib.requested.iter())
        .filter(|q| q.kind == RequestKind::DynamicImport)
        .map(|q| (q.specifier.as_deref(), q.resolved.clone()))
        .collect();
    // every computed specifier is one request
    assert_eq!(
        dynamic,
        [(Some("./x.ts"), Some(dir.join("x.ts"))), (None, None)]
    );
}

#[test]
fn the_form_of_json_and_built_in_modules() {
    let main = "import j from \"./d.json\" with { type: \"json\" };\nimport { readFileSync } from \"node:fs\";\n\
                console.log(j, typeof readFileSync);\n";
    let (t, dir) = table("forms", main, &[("d.json", "[1]")]);
    assert_eq!(record(&t, &dir, "d.json").form, ModuleForm::Json);
    let fs = (t.records.iter()).find(|r| r.path == Path::new("node:fs"));
    assert_eq!(fs.map(|r| r.form), Some(ModuleForm::Builtin));
    let j = &t.records[0].requested[0];
    assert_eq!(j.attributes, [("type".to_string(), "json".to_string())]);
    let _ = index(&t, &dir, "d.json");
}
