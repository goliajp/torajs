//! A `.json` module: the file's text is parsed at compile time and the
//! module is one `export default <literal>` section built from the
//! value, which the default binding then holds as one object shared by
//! every importer (a JSON module evaluates once, its default export is
//! the parsed value, and an invalid document fails the link with a
//! SyntaxError — ECMA-262 ParseJSONModule).

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use torajs_resolve::json::{self, Value};
use torajs_wtf8::Wtf8Buf;

use super::deconflict;
use crate::ast::{Ast, Expr, ExprId, PropKey, Stmt, UnaryOp};

pub(super) mod json_requests;

/// [`load_lib_section`](super::load_lib::load_lib_section) for a
/// `.json` file, answering the same four parts.
pub(super) fn load_json_section(
    ast: &mut Ast,
    target_path: &Path,
    base_dir: &Path,
    closure_paths: &mut HashSet<PathBuf>,
    closure_files: &mut Vec<(PathBuf, Vec<u8>)>,
) -> Result<(Vec<Stmt>, usize, PathBuf, deconflict::LibTableDelta), String> {
    let (src, value) = read_document(target_path, "import")?;
    let lib_expr_offset = ast.exprs.len();
    let default = literal(ast, &value);
    if closure_paths.insert(target_path.to_path_buf()) {
        closure_files.push((target_path.to_path_buf(), src));
    }
    let target_dir = target_path
        .parent()
        .map(Path::to_path_buf)
        .unwrap_or_else(|| base_dir.to_path_buf());
    let section = vec![Stmt::ExportDecl {
        inner: None,
        named: Vec::new(),
        default_expr: Some(default),
        source: None,
        star: None,
        type_only: false,
        type_named: Vec::new(),
        attributes: Vec::new(),
    }];
    Ok((
        section,
        lib_expr_offset,
        target_dir,
        deconflict::LibTableDelta::default(),
    ))
}

/// The bytes of a `.json` module file and the document they hold; an
/// invalid document is ParseJSONModule's SyntaxError. `verb` (`import`,
/// `require`) names how the program asked for the file in an error.
pub(super) fn read_document(path: &Path, verb: &str) -> Result<(Vec<u8>, Value), String> {
    let src = std::fs::read(path).map_err(|e| format!("{verb} {}: {e}", path.display()))?;
    // the host decodes the file as UTF-8 first: a BOM goes, bad bytes become U+FFFD
    let text = String::from_utf8_lossy(&src);
    let value = json::parse(text.strip_prefix('\u{feff}').unwrap_or(&text)).map_err(|e| {
        format!(
            "module resolution failure (SyntaxError): {verb} {} parse: {e}",
            path.display()
        )
    })?;
    Ok((src, value))
}

/// The literal expression that evaluates to `v`, as `JSON.parse` would
/// build it.
pub(super) fn literal(ast: &mut Ast, v: &Value) -> ExprId {
    let e = match v {
        Value::Null => Expr::Null,
        Value::Bool(b) => Expr::Bool(*b),
        // the JSON number grammar is a subset of Rust's float syntax, and
        // both round to nearest (`1e400` is Infinity); a leading `-` is
        // the negation a source literal spells, which keeps `-0` negative
        Value::Number(src) => {
            let magnitude = |digits: &str| -> f64 {
                digits
                    .parse()
                    .expect("a JSON number is a Rust float literal")
            };
            match src.strip_prefix('-') {
                Some(digits) => {
                    let expr = ast.add_expr(Expr::Number(magnitude(digits)));
                    Expr::Unary {
                        op: UnaryOp::Neg,
                        expr,
                    }
                }
                None => Expr::Number(magnitude(src)),
            }
        }
        Value::String(s) => Expr::String(wtf8(s)),
        Value::Array(items) => {
            let items = items.iter().map(|item| literal(ast, item)).collect();
            Expr::Array(items)
        }
        Value::Object(obj) => {
            let mut fields = Vec::with_capacity(obj.len());
            for (key, value) in obj.iter() {
                let value = literal(ast, value);
                // JSON.parse defines every member as an own data
                // property; a `__proto__: v` member of a literal would
                // set the prototype instead (§B.3.1), so the value is
                // recorded where the shorthand `{ __proto__ }` form is
                if key == "__proto__" {
                    ast.objlit_shorthand_proto_exprs.insert(value);
                }
                fields.push((PropKey::from(wtf8(key)), value));
            }
            Expr::ObjectLit { fields }
        }
    };
    ast.add_expr(e)
}

fn wtf8(s: &json::JsonString) -> Wtf8Buf {
    Wtf8Buf::from_bytes(s.as_wtf8_bytes().to_vec()).expect("a JSON string is well-formed WTF-8")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn section(tag: &str, text: &str) -> (Ast, Result<Vec<Stmt>, String>) {
        let dir =
            std::env::temp_dir().join(format!("torajs-load-json-{tag}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("a.json");
        std::fs::write(&path, text).unwrap();
        let mut ast = Ast::default();
        let (mut paths, mut files) = (HashSet::new(), Vec::new());
        let out = load_json_section(&mut ast, &path, &dir, &mut paths, &mut files).map(|(s, ..)| s);
        let _ = std::fs::remove_dir_all(&dir);
        (ast, out)
    }

    fn default_expr(stmts: &[Stmt]) -> ExprId {
        match stmts {
            [
                Stmt::ExportDecl {
                    default_expr: Some(e),
                    ..
                },
            ] => *e,
            other => panic!("{} statements", other.len()),
        }
    }

    #[test]
    fn a_document_is_one_default_export() {
        let (ast, out) = section(
            "ok",
            r#"{"__proto__": [1, -0, 1e400], "s": "\ud800", "n": null}"#,
        );
        let root = default_expr(&out.unwrap());
        let Expr::ObjectLit { fields } = &ast.exprs[root.0 as usize] else {
            panic!()
        };
        assert_eq!(fields.len(), 3);
        let (key, proto) = &fields[0];
        assert!(*key == "__proto__");
        assert!(ast.objlit_shorthand_proto_exprs.contains(proto));
        let Expr::Array(items) = &ast.exprs[proto.0 as usize] else {
            panic!()
        };
        let num = |e: ExprId| match ast.exprs[e.0 as usize] {
            Expr::Number(n) => n,
            _ => panic!(),
        };
        assert!(matches!(
            ast.exprs[items[1].0 as usize],
            Expr::Unary { op: UnaryOp::Neg, expr } if num(expr) == 0.0
        ));
        assert_eq!(num(items[2]), f64::INFINITY);
        let Expr::String(s) = &ast.exprs[fields[1].1.0 as usize] else {
            panic!()
        };
        assert_eq!(s.as_wtf8().code_unit_len(), 1);
        assert!(matches!(ast.exprs[fields[2].1.0 as usize], Expr::Null));
    }

    #[test]
    fn a_byte_order_mark_is_not_part_of_the_document() {
        let (ast, out) = section("bom", "\u{feff}[7]");
        let Expr::Array(items) = &ast.exprs[default_expr(&out.unwrap()).0 as usize] else {
            panic!()
        };
        assert_eq!(items.len(), 1);
    }

    #[test]
    fn an_invalid_document_fails_the_link() {
        let (_, out) = section("bad", "{\"a\": 1,}");
        let err = out.unwrap_err();
        assert!(
            err.starts_with("module resolution failure (SyntaxError): import "),
            "{err}"
        );
    }
}
