//! One module's statements read into its record (ParseModule steps
//! 2–11): the requests, the import entries and the three kinds of
//! export entries. The order fields are left to `settle`.

use std::ops::Range;
use std::path::Path;

use super::{ImportEntry, IndirectExport, LocalExport, ModuleRecord, Phase, Request, RequestKind};
use crate::ast::source_dunder_idents::is_program_binding;
use crate::ast::{Ast, ExportStar, Expr, ExprId, Stmt};
use crate::modules::dyn_import::DISPATCHER_NAME;
use crate::modules::load_text::{self, Synthetic};

/// The record of a module whose top-level statements are `stmts` and
/// whose expressions are `exprs`; its requests resolve against `dir`.
pub(super) fn read(
    ast: &Ast,
    stmts: &[Stmt],
    exprs: Range<usize>,
    dir: &Path,
    conds: &[&str],
) -> ModuleRecord {
    let mut r = ModuleRecord::default();
    let at = (dir, conds);
    // `export { x }` entries, sorted once every import entry is known
    let mut named_locals: Vec<LocalExport> = Vec::new();
    for s in stmts {
        match s {
            Stmt::ImportDecl {
                type_only: false,
                default,
                namespace,
                named,
                source,
                deferred,
                attributes,
                ..
            } => {
                let phase = if *deferred {
                    Phase::Defer
                } else {
                    Phase::Evaluation
                };
                let q = request(
                    &mut r,
                    at,
                    Some(source),
                    RequestKind::Import,
                    phase,
                    attributes,
                );
                let mut entry = |import_name: Option<&str>, local: &str| {
                    r.imports.push(ImportEntry {
                        request: q,
                        import_name: import_name.map(str::to_string),
                        local: local.to_string(),
                    })
                };
                if let Some(d) = default {
                    entry(Some("default"), d);
                }
                if let Some(ns) = namespace {
                    entry(None, ns);
                }
                for (orig, alias) in named {
                    entry(Some(orig), alias.as_deref().unwrap_or(orig));
                }
            }
            Stmt::ExportDecl {
                type_only: false,
                source: Some(source),
                star,
                named,
                attributes,
                ..
            } => {
                let q = request(
                    &mut r,
                    at,
                    Some(source),
                    RequestKind::Import,
                    Phase::Evaluation,
                    attributes,
                );
                match star {
                    Some(ExportStar::All) => r.star_exports.push(q),
                    Some(ExportStar::AsNamespace(n)) => r.indirect_exports.push(IndirectExport {
                        export_name: n.clone(),
                        request: q,
                        import_name: None,
                    }),
                    None => {
                        for (orig, alias) in named {
                            r.indirect_exports.push(IndirectExport {
                                export_name: alias.clone().unwrap_or_else(|| orig.clone()),
                                request: q,
                                import_name: Some(orig.clone()),
                            });
                        }
                    }
                }
            }
            Stmt::ExportDecl {
                type_only: false,
                source: None,
                inner,
                named,
                default_expr,
                ..
            } => {
                for (orig, alias) in named {
                    named_locals.push(LocalExport {
                        export_name: alias.clone().unwrap_or_else(|| orig.clone()),
                        local: orig.clone(),
                    });
                }
                if default_expr.is_some() {
                    r.local_exports.push(LocalExport {
                        export_name: "default".to_string(),
                        local: "*default*".to_string(),
                    });
                }
                if let Some(d) = inner {
                    declared(ast, d, &mut r.local_exports);
                }
            }
            _ => {}
        }
    }
    for e in named_locals {
        bind_export(&mut r, e);
    }
    for i in exprs {
        if let Some((spec, attributes)) = import_call(ast, &ast.exprs[i]) {
            let kind = RequestKind::DynamicImport;
            request(
                &mut r,
                at,
                spec.as_deref(),
                kind,
                Phase::Evaluation,
                &attributes,
            );
        }
    }
    r.has_tla = crate::ast::body_awaits(ast, stmts);
    r
}

/// ParseModule step 10: an `export { x }` of an imported binding `x`
/// exports what the import names, unless that is a namespace object.
fn bind_export(r: &mut ModuleRecord, e: LocalExport) {
    let import = (r.imports.iter()).find(|i| i.local == e.local && i.import_name.is_some());
    match import {
        Some(i) => {
            let indirect = IndirectExport {
                export_name: e.export_name,
                request: i.request,
                import_name: i.import_name.clone(),
            };
            r.indirect_exports.push(indirect);
        }
        None if !r.local_exports.contains(&e) => r.local_exports.push(e),
        None => {}
    }
}

/// The names an exported declaration binds; a destructuring one's
/// temporaries are not among them.
fn declared(ast: &Ast, s: &Stmt, out: &mut Vec<LocalExport>) {
    match s {
        Stmt::FnDecl { name, .. } | Stmt::ClassDecl { name, .. } | Stmt::LetDecl { name, .. } => {
            if is_program_binding(ast, name) {
                out.push(LocalExport {
                    export_name: name.clone(),
                    local: name.clone(),
                });
            }
        }
        Stmt::Multi(pieces) => pieces.iter().for_each(|p| declared(ast, p, out)),
        _ => {}
    }
}

/// An `import()` call (the parser spells each as a call of the
/// dispatcher): its specifier when that is a string literal, and the
/// attributes its options spell as a literal `{ with: { … } }`.
type ImportCall = (Option<String>, Vec<(String, String)>);

fn import_call(ast: &Ast, e: &Expr) -> Option<ImportCall> {
    let Expr::Call { callee, args } = e else {
        return None;
    };
    if !matches!(ast.get_expr(*callee), Expr::Ident(n) if n == DISPATCHER_NAME) {
        return None;
    }
    let spec = match args.first().map(|a| ast.get_expr(*a)) {
        Some(Expr::String(s)) => s.as_str().map(str::to_string),
        _ => None,
    };
    let attributes = args.get(1).map_or_else(Vec::new, |o| with_entries(ast, *o));
    Some((spec, attributes))
}

fn with_entries(ast: &Ast, opts: ExprId) -> Vec<(String, String)> {
    let fields = |e: ExprId| match ast.get_expr(e) {
        Expr::ObjectLit { fields } => Some(fields),
        _ => None,
    };
    let with = fields(opts).and_then(|f| f.iter().find(|(k, _)| *k == "with"));
    let Some(with) = with.and_then(|(_, w)| fields(*w)) else {
        return Vec::new();
    };
    (with.iter())
        .filter_map(|(k, v)| match ast.get_expr(*v) {
            Expr::String(s) => Some((k.to_string_lossy_owned(), s.as_str()?.to_string())),
            _ => None,
        })
        .collect()
}

/// The index of the request `source` makes (resolved against `dir`),
/// added unless the record already holds an equal one. A source the
/// loader marked as a text or bytes request is recorded as written.
fn request(
    r: &mut ModuleRecord,
    (dir, conds): (&Path, &[&str]),
    source: Option<&str>,
    kind: RequestKind,
    phase: Phase,
    attributes: &[(String, String)],
) -> u32 {
    let specifier = source.map(|s| load_text::request(s).unwrap_or(s).to_string());
    let held = (r.requested.iter()).position(|q| {
        q.specifier == specifier && q.kind == kind && q.phase == phase && q.attributes == attributes
    });
    if let Some(k) = held {
        return k as u32;
    }
    let resolved = specifier.as_deref().and_then(|s| {
        let synthetic = (attributes.iter())
            .find(|(k, _)| k == "type")
            .and_then(|(_, v)| Synthetic::of_type(v));
        let marked = synthetic.map(|k| load_text::marked(k, s));
        crate::modules::find_import(dir, marked.as_deref().unwrap_or(s), conds)
            .ok()
            .flatten()
    });
    r.requested.push(Request {
        specifier,
        kind,
        phase,
        attributes: attributes.to_vec(),
        resolved,
        target: None,
    });
    (r.requested.len() - 1) as u32
}
