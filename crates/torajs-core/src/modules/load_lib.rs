//! The BFS loop's worklist steps: [`seed_requests`] fills it with the
//! roots, [`pop_next`] picks the request to walk, [`load_lib_section`]
//! reads and parses the module it names into the shared arena. Split
//! from `modules.rs` (file budget) when the walk-order rule and the
//! per-module early-error check landed (rotation 630).

use crate::ast::{self, Ast, Stmt};
use crate::lexer;
use crate::parser;
use std::collections::{HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};

use super::graph::ModuleGraph;
use super::resolve_state::ResolveState;
use super::{WorkItem, deconflict};

/// Seed every root request onto the worklist: the entry's static
/// clauses (`static_resolution.rs`), then §13.3.10 dynamic-import
/// candidates — queued before `graph.roots` records so their
/// injections ride the dependency-order splice.
pub(super) fn seed_requests(
    ast: &mut Ast,
    base_dir: &Path,
    entry: Option<&Path>,
    work: &mut VecDeque<WorkItem>,
    graph: &mut ModuleGraph,
    conditions: &[&str],
) -> Result<
    (
        super::static_resolution::EntrySeed,
        super::dyn_import::DynTable,
    ),
    String,
> {
    // a requested module may import the entry back, and reads its
    // declarations by name the way the entry reads a module's
    let requests = ast.dyn_import_present
        || ast.stmts.iter().any(|s| {
            matches!(
                s,
                Stmt::ImportDecl { .. }
                    | Stmt::ExportDecl {
                        source: Some(_),
                        ..
                    }
            )
        });
    if requests {
        let stmts = std::mem::take(&mut ast.stmts);
        ast.stmts = super::split_decls::split_declarations(ast, stmts);
    }
    if !entry.is_some_and(super::declaration::is_javascript) {
        let exprs = 0..ast.exprs.len();
        (ast.declared_faces).typescript_source(exprs, &ast.exprs, &ast.stmts);
    }
    super::load_json::json_requests::check(&ast.stmts, base_dir, conditions)?;
    let mut entry_seed =
        super::static_resolution::seed_entry_requests(ast, base_dir, work, conditions)?;
    entry_seed.entry_path = entry.and_then(|p| p.canonicalize().ok());
    entry_seed.static_roots = graph.edges_since(work, 0);
    let static_len = work.len();
    let dyn_table = super::dyn_import::seed_candidates(ast, base_dir, work, conditions);
    entry_seed.dyn_roots = work
        .iter()
        .skip(static_len)
        .filter_map(|w| {
            w.namespace_alias
                .as_ref()
                .map(|n| (w.path.clone(), n.clone()))
        })
        .collect();
    graph.roots = graph.eval_edges_since(work, 0);
    graph.root_steps = ModuleGraph::defer_steps_since(work, 0).unwrap_or_default();
    Ok((entry_seed, dyn_table))
}

/// The next request to walk: any named / default / namespace request
/// before any side-effect-only load, FIFO within each. A side-effect
/// walk mangles every decl whose spelling collides with a reserved
/// name, so a requested spelling that reached the same module later
/// would meet its own decl already renamed — the census's loud
/// reject — purely because of the order the clauses happened to
/// queue in. Evaluation order is the graph's (`ModuleGraph`), not
/// the walk's, so the reordering changes what gets a name, never
/// when a module runs.
pub(super) fn pop_next(work: &mut VecDeque<WorkItem>) -> Option<WorkItem> {
    let i = work.iter().position(|w| !w.side_effect_only).unwrap_or(0);
    work.remove(i)
}

/// [`pop_next`] over the entry's static closure first; the dynamic-
/// import candidates join the worklist only once it drains. Every
/// module walked while `ResolveState::static_phase` holds is statically reachable
/// from the entry, so its body runs at program start
/// (`repeat_request::evaluation_role`); one first met after that
/// belongs to an `import()` alone.
///
/// An `import defer` request met during the static phase is held back
/// (`defer_phase::admit`), and its walks drain before the candidates
/// join: a candidate of a module a deferred namespace reaches then finds
/// the module's body already waiting there.
pub(super) fn pop_phased(
    st: &mut super::resolve_state::ResolveState,
    dyn_work: &mut VecDeque<WorkItem>,
) -> Option<WorkItem> {
    loop {
        if st.work.is_empty() {
            st.static_phase = false;
            st.work.append(&mut st.defer.held);
            if st.work.is_empty() {
                st.defer.candidates_joined |= !dyn_work.is_empty();
                st.work.append(dyn_work);
            }
        }
        let item = pop_next(&mut st.work)?;
        if let Some(item) = super::defer_phase::admit(st, item) {
            return Some(item);
        }
    }
}

impl ResolveState {
    /// The next request ([`pop_phased`]), the module's declaration file
    /// read for its requester: the module last walked, which stamps the
    /// requests it queued (`work_item::stamp_from`).
    pub(super) fn pop_request(&mut self, dyn_work: &mut VecDeque<WorkItem>) -> Option<WorkItem> {
        super::work_item::stamp_from(&mut self.work, &self.walked);
        super::work_item::stamp_from(dyn_work, &self.walked);
        let w = pop_phased(self, dyn_work)?;
        let by = w.from.clone().unwrap_or_else(|| self.walked.clone());
        self.note_declaration(&w.path, &by);
        self.walked = super::work_item::Requester::of(&w.path, &self.walked.dir);
        super::declaration::asked::walking(self.walked.javascript);
        Some(w)
    }

    /// The section a value walk loads ([`load_lib_section`]), its
    /// `type: "json"` requests checked (`json_requests::check`).
    pub(super) fn load_walked(
        &mut self,
        ast: &mut Ast,
        target_path: &Path,
        base_dir: &Path,
        conditions: &[&str],
    ) -> Result<(Vec<Stmt>, usize, PathBuf, deconflict::LibTableDelta), String> {
        let loaded = self.load_section(ast, target_path, base_dir)?;
        (self.ns.exports).note(target_path, &loaded.0, &loaded.2, conditions);
        super::load_json::json_requests::check(&loaded.0, &loaded.2, conditions)?;
        Ok(loaded)
    }

    /// [`load_lib_section`] with the module's declaration file as now
    /// known, noting a JavaScript module loaded without one.
    pub(super) fn load_section(
        &mut self,
        ast: &mut Ast,
        path: &Path,
        base_dir: &Path,
    ) -> Result<(Vec<Stmt>, usize, PathBuf, deconflict::LibTableDelta), String> {
        let declaration = self.declarations.file(path);
        if super::declaration::is_javascript(path) {
            if declaration.is_some() {
                self.undeclared.remove(path);
            } else {
                self.undeclared.insert(path.to_path_buf());
            }
        }
        load_lib_section(
            ast,
            path,
            base_dir,
            declaration,
            &mut self.closure_paths,
            &mut self.closure_files,
            &mut self.declared_faces,
        )
    }
}

/// Read, tokenize, and parse one module file into the shared arena,
/// recording it for the compile-closure cache key; answers the
/// drained lib section, the arena offset its expressions start at,
/// and the directory its own imports resolve against. `declaration` is
/// the module's declaration file.
pub(super) fn load_lib_section(
    ast: &mut Ast,
    target_path: &Path,
    base_dir: &Path,
    declaration: Option<super::declaration::Declaration<'_>>,
    closure_paths: &mut HashSet<PathBuf>,
    closure_files: &mut Vec<(PathBuf, Vec<u8>)>,
    declared_faces: &mut HashMap<PathBuf, super::declaration::Faces>,
) -> Result<(Vec<Stmt>, usize, PathBuf, deconflict::LibTableDelta), String> {
    if target_path.extension().is_some_and(|e| e == "json") {
        return super::load_json::load_json_section(
            ast,
            target_path,
            base_dir,
            closure_paths,
            closure_files,
        );
    }
    let builtin = super::load_builtin::builtin_source(target_path);
    let is_file = builtin.is_none();
    let src_text = match builtin {
        Some(src) => src,
        None => std::fs::read_to_string(target_path)
            .map_err(|e| format!("import {}: {e}", target_path.display()))?,
    };
    // A requested module that fails to parse is a SyntaxError of the
    // link phase (ParseModule fails, the whole graph fails —
    // §16.2.1.5); the resolver's own marker composes the reject the
    // CLI's `import error:` prefix makes recognizable. A file that
    // cannot be READ is the host's error and keeps its plain message.
    let dialect = parser::Dialect::of_path(target_path);
    let tokens = lexer::tokenize_as(&src_text, false, dialect).map_err(|e| {
        format!(
            "module resolution failure (SyntaxError): import {} lex: {e}",
            target_path.display()
        )
    })?;
    let lib_expr_offset = ast.exprs.len();
    let entry_type_spans = ast.type_ann_spans.len();
    // Knife D — snapshot the name-keyed class tables around the lib's
    // parse: the diff tells the census which rows THIS file wrote, so
    // a class rename can split rows that a same-named entry class
    // merged into (see `class_rename`'s module doc).
    let table_snap = deconflict::snapshot_class_tables(ast);
    // the entry's own JSX was desugared before the resolver ran; the
    // lib's pragmas are its own
    let entry_jsx_at = ast.jsx_at.take();
    let entry_pragmas = std::mem::take(&mut ast.jsx_pragmas);
    let lib_offset = parser::parse_into_as(&src_text, &tokens, ast, dialect).map_err(|e| {
        format!(
            "module resolution failure (SyntaxError): import {} parse: {e}",
            target_path.display()
        )
    })?;
    crate::ast::desugar_jsx(ast, lib_expr_offset, lib_offset, &src_text)
        .map_err(|e| format!("import {}: {e}", target_path.display()))?;
    if !super::declaration::is_javascript(target_path) {
        let exprs = lib_expr_offset..ast.exprs.len();
        (ast.declared_faces).typescript_source(exprs, &ast.exprs, &ast.stmts[lib_offset..]);
    }
    ast.jsx_at = entry_jsx_at;
    ast.jsx_pragmas = entry_pragmas;
    let table_delta = deconflict::diff_class_tables(ast, &table_snap);
    // A lib expression's recorded span indexes the LIB file's text,
    // but every span consumer slices the MAIN file's `ast.source`
    // (`splice_injections` clears the Stmt-side spans for the same
    // reason). The arrow / fn-expr spans ride per-ExprId, and a
    // lifted closure decl inherits its arrow's span (B1b) — reset
    // the lib slice to the (0,0) "no user source" sentinel so
    // `intern_fn_source` answers the native form instead of slicing
    // out of bounds (or silently wrong text) on the entry's source.
    for sp in ast.expr_spans[lib_expr_offset..].iter_mut() {
        *sp = lexer::Span { start: 0, end: 0 };
    }
    // the type annotations erased out of a function's source text are
    // spans of the entry's text too
    ast.type_ann_spans.truncate(entry_type_spans);
    // a built-in module has no file an edit could change
    if is_file && closure_paths.insert(target_path.to_path_buf()) {
        closure_files.push((target_path.to_path_buf(), src_text.into_bytes()));
    }
    let target_dir = target_path
        .parent()
        .map(Path::to_path_buf)
        .unwrap_or_else(|| base_dir.to_path_buf());
    let lib_section: Vec<Stmt> = ast.stmts.drain(lib_offset..).collect();
    // §16.2.1.5 CreateImportBinding — the library's writes to its own
    // import bindings are runtime TypeErrors like the entry's; judged
    // on the library's own arena range while its spellings are still
    // the source's.
    let mut import_bindings: HashSet<String> = HashSet::new();
    for s in &lib_section {
        if let Stmt::ImportDecl {
            named,
            default,
            namespace,
            ..
        } = s
        {
            for (orig, alias) in named {
                import_bindings.insert(alias.as_deref().unwrap_or(orig).to_string());
            }
            import_bindings.extend(default.iter().cloned());
            import_bindings.extend(namespace.iter().cloned());
        }
    }
    super::static_resolution::reject_import_binding_writes(
        ast,
        &import_bindings,
        lib_expr_offset..ast.exprs.len(),
    );
    // §14.8.1 / §14.9.1 — this module's own `break` / `continue`
    // early errors, judged here rather than on the spliced program
    // (where they would read as the entry's parse error).
    if let Some(msg) = ast::early_label_errors_in(&lib_section, &ast.exprs[lib_expr_offset..]) {
        return Err(format!(
            "module resolution failure (SyntaxError): import {} parse: {msg}",
            target_path.display()
        ));
    }
    // §16.2.1.1 — and its top-level redeclarations (a requested
    // module is module code whatever the entry's goal).
    if let Some(msg) = crate::ast_early_redecl::module_top_level_redecl(&lib_section) {
        return Err(format!(
            "module resolution failure (SyntaxError): import {} parse: {msg}",
            target_path.display()
        ));
    }
    let mut lib_section = super::split_decls::split_declarations(ast, lib_section);
    let faces = super::declaration::faces_for(
        ast,
        &mut lib_section,
        declaration,
        closure_paths,
        closure_files,
    );
    if !faces.is_empty() {
        declared_faces.insert(target_path.to_path_buf(), faces);
    }
    Ok((lib_section, lib_expr_offset, target_dir, table_delta))
}
