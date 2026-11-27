//! The faces of units no source writes, synthesized from what the
//! injection declares.

use super::{Surface, export_names, exported};
use torajs_core::ast::unit_marks::{STREAMS_FACTORIES, UnitSpec};
use torajs_core::ast::{Ast, Stmt};

impl Surface {
    /// The face of the unit `unit` compiled from the injected `Error`
    /// hierarchy, which no source writes: each class the injection
    /// declares, exported, and the init of each one's prologue, an
    /// exported function taking nothing and returning `void`.
    pub fn of_error_hierarchy(unit: &UnitSpec) -> Surface {
        let mut ast = Ast::default();
        let classes = torajs_core::ast::error_hierarchy(&mut ast);
        let mut stmts = Vec::new();
        for c in classes {
            let Stmt::ClassDecl { name, .. } = &c else {
                continue;
            };
            let init = unit.class_init_name(name);
            stmts.push(exported_decl(c));
            stmts.push(exported_decl(init_decl(init)));
        }
        ast.stmts = stmts;
        let names = export_names(&ast);
        let exports = exported(&ast, &names);
        Surface {
            ast,
            starts: vec![0],
            exports,
            names,
        }
    }
}

impl Surface {
    /// The face of the streams unit `unit`: the stream classes as the
    /// unit's source splices them, each public one exported (one with a
    /// hidden name), the init of every class's prologue, an exported
    /// function taking nothing and returning `void`, and the function
    /// constructing each public generic class.
    pub fn of_streams(unit: &UnitSpec) -> Result<Surface, String> {
        let (src, public) = torajs_core::ast::unit_marks::streams_source();
        let mut s = Surface::parse(&[src.as_str()])?;
        let mut stmts = Vec::new();
        for st in std::mem::take(&mut s.ast.stmts) {
            let Stmt::ClassDecl { name, .. } = &st else {
                let factories =
                    matches!(&st, Stmt::FnDecl { name, .. } if name == STREAMS_FACTORIES);
                stmts.push(if factories { exported_decl(st) } else { st });
                continue;
            };
            let init = unit.class_init_name(name);
            let export = public.contains(&name.as_str());
            stmts.push(if export { exported_decl(st) } else { st });
            stmts.push(exported_decl(init_decl(init)));
        }
        s.ast.stmts = stmts;
        s.names = export_names(&s.ast);
        s.exports = exported(&s.ast, &s.names);
        Ok(s)
    }
}

/// `export <decl>`.
fn exported_decl(decl: Stmt) -> Stmt {
    Stmt::ExportDecl {
        inner: Some(Box::new(decl)),
        named: Vec::new(),
        default_expr: None,
        source: None,
        star: None,
        type_only: false,
        type_named: Vec::new(),
        attributes: Vec::new(),
    }
}

/// `function <name>(): void {}`, the face of a class's init.
fn init_decl(name: String) -> Stmt {
    Stmt::FnDecl {
        name,
        type_params: Vec::new(),
        params: Vec::new(),
        return_type: Some("void".to_string()),
        body: Vec::new(),
        is_generator: false,
        span: torajs_core::lexer::Span { start: 0, end: 0 },
    }
}
