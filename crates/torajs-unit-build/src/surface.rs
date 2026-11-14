//! The source of a built-in module read on its own, as written: what
//! it exports and where each declaration stands. The unit's lint reads
//! it, and so do the rows that carry what only the source says (a
//! class's parent, a field's type).

use torajs_core::ast::unit_marks::UnitSpec;
use torajs_core::ast::{Ast, Expr, Stmt};
use torajs_core::parser::Dialect;
use torajs_core::{lexer, modules, parser};

/// A built-in module's source, parsed.
pub struct Surface {
    pub ast: Ast,
    /// Where each piece of the source starts, in bytes.
    starts: Vec<usize>,
    /// The declarations the module exports, each once.
    pub exports: Vec<Exported>,
    /// Every name the module exports a declaration under, with the
    /// declaration's name: `("default", "EventEmitter")`.
    pub names: Vec<(String, String)>,
}

/// One exported declaration.
pub enum Exported {
    /// A `Stmt::FnDecl`.
    Function(Stmt),
    /// A `Stmt::ClassDecl`.
    Class(Stmt),
    /// A `const` binding.
    Const(String),
}

impl Exported {
    /// The declaration's name.
    pub fn name(&self) -> &str {
        match self {
            Exported::Function(s) | Exported::Class(s) => decl_name(s).unwrap_or_default(),
            Exported::Const(n) => n,
        }
    }
}

/// A place in a module's source: the piece it is in and the line
/// there, both from 1.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Place {
    pub piece: usize,
    pub line: usize,
}

impl Surface {
    /// The source of the built-in module `name`, parsed; `Err` when tr
    /// writes no source for it or the source does not parse.
    pub fn of_builtin(name: &str) -> Result<Surface, String> {
        let pieces = modules::builtin_source_pieces(name)
            .ok_or_else(|| format!("`{name}` is no built-in module written as TypeScript"))?;
        Surface::parse(pieces)
    }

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

    /// The source the pieces concatenate to, parsed.
    pub fn parse(pieces: &[&str]) -> Result<Surface, String> {
        let mut starts = Vec::with_capacity(pieces.len());
        let mut src = String::new();
        for p in pieces {
            starts.push(src.len());
            src.push_str(p);
        }
        let tokens = lexer::tokenize(&src)?;
        let mut ast = parser::parse_program(&src, &tokens, false, Dialect::Ts)?;
        ast.source = src;
        let names = export_names(&ast);
        let exports = exported(&ast, &names);
        Ok(Surface {
            ast,
            starts,
            exports,
            names,
        })
    }

    /// The place of byte `at` of the source.
    pub fn place(&self, at: usize) -> Place {
        let piece = self.starts.partition_point(|&s| s <= at).max(1);
        let from = self.starts[piece - 1];
        let line = 1 + self.ast.source[from..at].matches('\n').count();
        Place { piece, line }
    }

    /// Where the class `name` is declared, in bytes.
    pub fn class_at(&self, name: &str) -> Option<usize> {
        let src = &self.ast.source;
        let pat = format!("class {name}");
        src.match_indices(&pat)
            .map(|(i, _)| i)
            .find(|&i| !src[i + pat.len()..].starts_with(|c: char| c.is_alphanumeric() || c == '_'))
    }

    /// The parent class `class` names in its `extends`, when that is a
    /// name.
    pub fn parent(&self, class: &str) -> Option<&str> {
        self.classes().find_map(|s| match s {
            Stmt::ClassDecl { name, parent, .. } if name == class => {
                match self.ast.get_expr((*parent)?) {
                    Expr::Ident(p) => Some(p.as_str()),
                    _ => None,
                }
            }
            _ => None,
        })
    }

    /// Every class the module declares at its top level.
    pub fn classes(&self) -> impl Iterator<Item = &Stmt> {
        top_level(&self.ast).filter(|s| matches!(s, Stmt::ClassDecl { .. }))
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

/// The module's top-level declarations, an exported one as the
/// declaration itself.
fn top_level(ast: &Ast) -> impl Iterator<Item = &Stmt> {
    ast.stmts.iter().map(|s| match s {
        Stmt::ExportDecl { inner: Some(s), .. } => &**s,
        s => s,
    })
}

/// Each name `ast` exports a declaration of its own under, with the
/// declaration's name, in source order.
fn export_names(ast: &Ast) -> Vec<(String, String)> {
    let mut names = Vec::new();
    for s in &ast.stmts {
        let Stmt::ExportDecl {
            inner,
            named,
            default_expr,
            source: None,
            ..
        } = s
        else {
            continue;
        };
        if let Some(n) = inner.as_deref().and_then(decl_name) {
            names.push((n.to_string(), n.to_string()));
        }
        for (local, alias) in named {
            names.push((
                alias.clone().unwrap_or_else(|| local.clone()),
                local.clone(),
            ));
        }
        if let Some(Expr::Ident(n)) = default_expr.map(|e| ast.get_expr(e)) {
            names.push(("default".to_string(), n.clone()));
        }
    }
    names
}

/// The declarations `names` export, each once.
fn exported(ast: &Ast, names: &[(String, String)]) -> Vec<Exported> {
    let mut out = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for (_, n) in names {
        if !seen.insert(n.clone()) {
            continue;
        }
        let decl = top_level(ast).find(|s| decl_name(s) == Some(n.as_str()));
        match decl {
            Some(s @ Stmt::FnDecl { .. }) => out.push(Exported::Function(s.clone())),
            Some(s @ Stmt::ClassDecl { .. }) => out.push(Exported::Class(s.clone())),
            Some(Stmt::LetDecl { mutable: false, .. }) => out.push(Exported::Const(n.clone())),
            _ => {}
        }
    }
    out
}

/// The name a top-level declaration binds.
fn decl_name(s: &Stmt) -> Option<&str> {
    match s {
        Stmt::FnDecl { name, .. } | Stmt::ClassDecl { name, .. } | Stmt::LetDecl { name, .. } => {
            Some(name)
        }
        _ => None,
    }
}

/// The classes this source declares without exporting that an exported
/// class extends, directly or through another, each once.
pub(crate) fn unexported_ancestors(s: &Surface) -> Vec<&Stmt> {
    let decls: Vec<&Stmt> = (s.ast.stmts.iter())
        .map(|st| match st {
            Stmt::ExportDecl { inner: Some(i), .. } => &**i,
            st => st,
        })
        .filter(|st| matches!(st, Stmt::ClassDecl { .. }))
        .collect();
    let named = |n: &str| decls.iter().copied().find(|d| class_name(d) == Some(n));
    let exported: Vec<&str> = (s.exports.iter())
        .filter_map(|e| match e {
            Exported::Class(c) => class_name(c),
            _ => None,
        })
        .collect();
    let mut out: Vec<&Stmt> = Vec::new();
    for e in &exported {
        let mut cur = named(e);
        while let Some(Stmt::ClassDecl { parent, .. }) = cur {
            cur = s.ast.parent_ident_name(*parent).and_then(named);
            match cur {
                Some(p) if !exported.contains(&class_name(p).unwrap_or_default()) => {
                    if out.iter().any(|o| std::ptr::eq(*o, p)) {
                        break;
                    }
                    out.push(p);
                }
                _ => {}
            }
        }
    }
    out
}

fn class_name(st: &Stmt) -> Option<&str> {
    match st {
        Stmt::ClassDecl { name, .. } => Some(name.as_str()),
        _ => None,
    }
}
