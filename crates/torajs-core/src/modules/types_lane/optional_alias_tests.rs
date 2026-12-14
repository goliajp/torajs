use super::{Ast, COUNTS, PropKey, Stmt, Tree, counted_resolve, marks, names};
use crate::modules::inject_export::{Landings, inject_export_inner};
use crate::modules::types_lane::optional::{
    self as optional, OptionalMembers, Origins, TypeOptionalMembers,
};
use crate::modules::types_lane::type_key;
use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::Arc;

fn package(tree: &Tree, key: &str) {
    tree.write("node_modules/pkg/package.json", r#"{"main":"index.js"}"#);
    tree.write(
        "node_modules/pkg/index.js",
        "export function add(x) { return x + 1; }",
    );
    tree.write(
        "node_modules/@types/pkg/index.d.ts",
        &format!("export interface T {{ {key}?: number }};"),
    );
}

#[test]
fn both_early_walks_publish_only_the_agreed_declaration_file_types() {
    early("x");
}

fn early(key: &str) {
    for import in ["import {add} from 'pkg';", "import type {T} from 'pkg';"] {
        for agree in [false, true] {
            let tree = Tree::new();
            package(&tree, key);
            tree.write(
                "sub/user.ts",
                "import {add} from 'pkg'; export const nested = add(1);",
            );
            let member = if agree {
                "?: number"
            } else {
                ": number | undefined"
            };
            tree.write(
                "sub/node_modules/@types/pkg/index.d.ts",
                &format!("export interface T {{ {key}{member} }};"),
            );
            let entry =
                format!("{import} import {{nested}} from './sub/user'; console.log(nested);");
            check_package(&tree, &entry, "sub/user.ts", key, agree);
        }
    }
}

#[test]
fn an_already_loaded_javascript_module_can_get_its_types_late() {
    let tree = Tree::new();
    package(&tree, "x");
    tree.write(
        "first.js",
        "import {add} from 'pkg'; export const first = add(1);",
    );
    tree.write(
        "second.ts",
        "import {add} from 'pkg'; export const second = add(2);",
    );
    let (ast, counts) = counted_resolve(
        &tree,
        "import {first} from './first.js'; import {second} from './second'; console.log(first, second);",
    );
    assert_eq!(counts, [1, 1, 1, 1, 1]);
    assert_eq!(names(&ast), ["T"]);
    assert_eq!(marks(&ast, "T", "x"), (true, true));
}

#[test]
fn late_declarations_publish_only_when_both_importers_agree() {
    late("x");
}

fn late(key: &str) {
    let tree = Tree::new();
    package(&tree, key);
    for (file, export, arg) in [
        ("first.js", "first", 1),
        ("second.ts", "second", 2),
        ("sub/third.ts", "third", 3),
    ] {
        tree.write(
            file,
            &format!("import {{add}} from 'pkg'; export const {export} = add({arg});"),
        );
    }
    let entry = "import {first} from './first.js'; import {second} from './second';
        import {third} from './sub/third'; console.log(first, second, third);";
    for (agree, member) in [(true, "?:number"), (false, ": number | undefined")] {
        tree.write(
            "sub/node_modules/@types/pkg/index.d.ts",
            &format!("export interface T {{ {key}{member} }};"),
        );
        let counts = check_package(&tree, entry, "sub/third.ts", key, agree);
        let retained = usize::from(agree);
        assert_eq!(counts, [1, 1, 1, retained, retained]);
    }
}

fn check_package(tree: &Tree, entry: &str, importer: &str, key: &str, agree: bool) -> [usize; 5] {
    let mut ast = tree.make_entry(entry);
    COUNTS.replace(Some([0; 5]));
    let files = tree.resolve(&mut ast).unwrap();
    let counts = COUNTS.take().unwrap();
    let primary = format!("export interface T {{ {key}?: number }};");
    assert!(files.iter().any(
        |(path, text)| path.ends_with("node_modules/@types/pkg/index.d.ts")
            && !path.ends_with("sub/node_modules/@types/pkg/index.d.ts")
            && text == primary.as_bytes()
    ));
    assert!(files.iter().any(|(path, _)| path.ends_with(importer)));
    assert!(counts[1] > 0);
    println!(
        "package {entry} {key} agree={agree} {:?} {:?} {counts:?}",
        names(&ast),
        marks(&ast, "T", key)
    );
    assert_eq!(names(&ast), if agree { &["T"][..] } else { &[] });
    if agree {
        check_fields(&ast, "T", key, "__undef(number)");
    }
    assert_eq!(marks(&ast, "T", key), (agree, agree));
    assert_eq!(counts[4], usize::from(agree));
    counts
}

#[test]
fn declaration_files_preserve_optional_alias_keys_only_on_agreement() {
    early("__alias__");
    late("__alias__");
}

fn check_fields(ast: &Ast, owner: &str, key: &str, ann: &str) {
    let (fields, origin) = ast
        .stmts
        .iter()
        .find_map(|stmt| match stmt {
            Stmt::TypeDecl {
                name,
                fields,
                optional,
                ..
            } if name == owner => Some((fields, optional)),
            _ => None,
        })
        .unwrap();
    assert_eq!(fields, &[(PropKey::from(key), ann.to_string())]);
    assert!(origin.is_none());
}

fn check_wrapper(ast: &Ast, key: &str) {
    check_fields(ast, "Local", "__alias__", "T");
    assert_eq!(marks(ast, "Local", key), (false, false));
    assert_eq!(marks(ast, "Local", "__alias__"), (false, false));
}

fn check_import(tree: &Tree, entry: &str, key: &str) {
    let (ast, counts) = counted_resolve(tree, entry);
    println!(
        "entry={entry:?} key={key} {:?} {:?} {counts:?}",
        names(&ast),
        marks(&ast, "T", key)
    );
    assert_eq!(counts[4], 1);
    assert_eq!(marks(&ast, "T", key), (true, true));
    check_fields(&ast, "T", key, "__undef(number)");
    if entry.contains("Local") {
        assert_eq!(names(&ast), ["T", "Local"]);
        check_wrapper(&ast, key);
    } else {
        assert_eq!(names(&ast), ["T"]);
    }
}

#[test]
fn structural_types_retain_optional_fields_across_import_forms() {
    let tree = Tree::new();
    for (kind, eq) in [("interface", ""), ("type", "=")] {
        for key in ["__alias__", "ordinary"] {
            let lib = format!("export {kind} T {eq} {{ {key}?: number }};");
            tree.write("lib.ts", &lib);
            println!("{lib}");
            for entry in [
                "import type { T } from './lib';",
                "import type { T as Local } from './lib';",
                "import './lib';",
            ] {
                check_import(&tree, entry, key);
            }
        }
    }
}

fn origin(stmt: &Stmt) -> Option<&TypeOptionalMembers> {
    let Stmt::TypeDecl { optional, .. } = stmt else {
        panic!("expected type")
    };
    optional.as_ref()
}

fn inject(inner: Stmt, ledger: &mut HashSet<String>, out: &mut Vec<Stmt>) {
    let mut landings = Landings {
        path: Path::new("lib.ts"),
        first: &mut HashMap::new(),
        ambiguous: &mut HashSet::new(),
        aliases: &mut Vec::new(),
    };
    inject_export_inner(
        &mut Ast::default(),
        out,
        inner,
        &HashSet::from(["T"]),
        &HashMap::from([("T", vec!["T", "Local"])]),
        None,
        ledger,
        &HashMap::new(),
        &HashSet::new(),
        &mut landings,
    );
}

fn check_injection(key: &str, mut ledger: HashSet<String>) {
    let src = format!("interface Old {{ old?: number }} export interface T {{ {key}?: number }}");
    let mut ast = Ast::default();
    let tokens = crate::lexer::tokenize(&src).unwrap();
    COUNTS.replace(Some([0; 5]));
    let (parsed, marked) = OptionalMembers::defer_types(&mut ast, |ast| {
        crate::parser::parse_into(&src, &tokens, ast)
    });
    parsed.unwrap();
    assert!(marked);
    let mut sources = None;
    let mut stmt = ast.stmts.pop().unwrap();
    Origins::collect(&mut sources, 0, std::slice::from_mut(&mut stmt));
    let mut sources = sources.unwrap();
    let source = Arc::clone(sources.0.get(&0).unwrap());
    assert!(sources.restore(0, &mut stmt));
    assert!(sources.0.is_empty());
    let Stmt::ExportDecl {
        inner: Some(inner), ..
    } = stmt
    else {
        panic!("expected export")
    };
    let before = ast.stmts.len();
    assert_eq!(before, 1);
    let old = Arc::clone(origin(&ast.stmts[0]).unwrap());
    let fresh = ledger.is_empty();
    inject(*inner, &mut ledger, &mut ast.stmts);
    let landed = optional::has_origin(&ast.stmts[before..]);
    let added = ast.stmts.split_off(before);
    assert_eq!(names(&ast), ["Old"]);
    assert!(Arc::ptr_eq(&old, origin(&ast.stmts[0]).unwrap()));
    ast.stmts = added;
    assert_eq!(landed, fresh);
    if fresh {
        assert_eq!(names(&ast), ["T", "Local"]);
        assert!(Arc::ptr_eq(origin(&ast.stmts[0]).unwrap(), &source));
    } else {
        assert_eq!(names(&ast), ["Local"]);
    }
    check_wrapper(&ast, key);
    check_publication(ast, key, landed);
}

fn check_publication(mut ast: Ast, key: &str, landed: bool) {
    let path = Path::new("lib.ts");
    let mut paths = None;
    if landed {
        optional::note_path(&mut paths, path);
    }
    let mut injections = HashMap::from([(path.to_owned(), ast.stmts)]);
    let retained = optional::retained(paths, &mut injections);
    optional::publish(&mut ast.optional_members, retained);
    ast.stmts = injections.remove(path).unwrap();
    let counts = COUNTS.take().unwrap();
    println!(
        "injection {key} {:?} {:?} {counts:?}",
        names(&ast),
        marks(&ast, "T", key)
    );
    assert_eq!(counts[4], usize::from(landed));
    assert_eq!(marks(&ast, "T", key), (landed, landed));
    if landed {
        check_fields(&ast, "T", key, "__undef(number)");
    }
    check_wrapper(&ast, key);
}

#[test]
fn only_originals_carry_members_through_value_injection() {
    for key in ["__alias__", "ordinary"] {
        check_injection(key, HashSet::new());
        check_injection(key, HashSet::from([type_key("T")]));
    }
    let tree = Tree::new();
    tree.write("lib.ts", "export interface T { __alias__?: number }");
    check_import(&tree, "import { T, T as Local } from './lib';", "__alias__");
}
