//! `tr check --print-modules`: the module records of a program as
//! text, one block per module in load order, then how the table's
//! evaluation order compares with the one the build splices modules in.

use std::collections::HashMap;
use std::fmt::Write;
use std::path::{Path, PathBuf};

use torajs_core::modules::record::{
    ModuleForm, ModuleRecord, ModuleTable, Phase, Request, RequestKind, identity,
};
use torajs_core::modules::symbol::builtin_name;

/// The table, each module named by its identity relative to
/// `base_dir`; an error when a module's path has none.
pub(crate) fn render(t: &ModuleTable, base_dir: &Path) -> Result<String, String> {
    let r = t.reconcile();
    let names = names(t, [&t.walk_order, &r.only_table, &r.only_walk], base_dir)?;
    let id = |p: &Path| names[p].clone();
    let mut out = format!(
        "modules: {} (an import.defer() call reads as import(), in the evaluation phase)\n",
        t.records.len()
    );
    for (k, r) in t.records.iter().enumerate() {
        module(&mut out, k, r, &id);
    }
    let ids = |ps: &[PathBuf]| match ps {
        [] => "(none)".to_string(),
        ps => ps.iter().map(|p| id(p)).collect::<Vec<_>>().join(" "),
    };
    let _ = writeln!(out, "walk order: {}", ids(&t.walk_order));
    let order = if r.order_agrees { "agrees" } else { "differs" };
    let scc = match r.scc_agrees {
        Some(true) => "agree",
        Some(false) => "differ",
        None => "skipped (import defer)",
    };
    let _ = writeln!(out, "reconcile: order {order}; components {scc}");
    let _ = writeln!(out, "only in table: {}", ids(&r.only_table));
    let _ = writeln!(out, "only in walk: {}", ids(&r.only_walk));
    Ok(out)
}

/// The shown name of every path the listing prints: the records', the
/// unloaded requests' and those of `lists`.
fn names(
    t: &ModuleTable,
    lists: [&[PathBuf]; 3],
    base_dir: &Path,
) -> Result<HashMap<PathBuf, String>, String> {
    let records = t.records.iter().map(|r| &r.path);
    let resolved =
        (t.records.iter().flat_map(|r| &r.requested)).filter_map(|q| q.resolved.as_ref());
    let mut names = HashMap::new();
    for p in records.chain(resolved).chain(lists.into_iter().flatten()) {
        if !names.contains_key(p) {
            let s = identity(p, base_dir)?;
            let s = match builtin_name(&s) {
                Some(name) => specifier_of_builtin(name),
                // a text or bytes module is its file's path plus a marker
                // suffix; its form says which
                None => s.split('\0').next().unwrap_or_default().to_string(),
            };
            names.insert(p.clone(), s);
        }
    }
    Ok(names)
}

/// The specifier a program writes for the builtin module `name`, in its
/// canonical form: `fs` and `node:fs` both name `node:fs`, and tr's own
/// modules, loaded under `tr/`, are `tr:<name>`. The identity itself
/// stays internal: it only keys symbols.
fn specifier_of_builtin(name: &str) -> String {
    match name.strip_prefix("tr/") {
        Some(own) => format!("tr:{own}"),
        None => format!("node:{name}"),
    }
}

fn module(out: &mut String, k: usize, r: &ModuleRecord, id: &dyn Fn(&Path) -> String) {
    let form = match r.form {
        ModuleForm::Esm => "esm",
        ModuleForm::Cjs => "cjs",
        ModuleForm::Json => "json",
        ModuleForm::Text => "text",
        ModuleForm::Bytes => "bytes",
        ModuleForm::Builtin => "builtin",
    };
    let tla = if r.has_tla { " tla" } else { "" };
    let _ = writeln!(
        out,
        "#{k} {} {form} post={} scc=#{}{tla}",
        id(&r.path),
        r.post_order,
        r.scc
    );
    for q in &r.requested {
        let _ = writeln!(out, "  request {}", request(q, id));
    }
    let spec = |i: u32| specifier(&r.requested[i as usize]);
    for i in &r.imports {
        let name = i.import_name.as_deref().unwrap_or("*");
        let _ = writeln!(
            out,
            "  import {name} from {} as {}",
            spec(i.request),
            i.local
        );
    }
    for e in &r.local_exports {
        let _ = writeln!(out, "  export {} as {}", e.local, e.export_name);
    }
    for e in &r.indirect_exports {
        let name = e.import_name.as_deref().unwrap_or("*");
        let (from, as_) = (spec(e.request), &e.export_name);
        let _ = writeln!(out, "  export {name} from {from} as {as_}");
    }
    for s in &r.star_exports {
        let _ = writeln!(out, "  export * from {}", spec(*s));
    }
}

fn specifier(q: &Request) -> String {
    q.specifier
        .as_ref()
        .map_or_else(|| "<computed>".to_string(), |s| format!("{s:?}"))
}

fn request(q: &Request, id: &dyn Fn(&Path) -> String) -> String {
    let kind = match q.kind {
        RequestKind::Import => "import",
        RequestKind::DynamicImport => "import()",
        RequestKind::Require => "require",
    };
    let mut s = format!("{} {kind}", specifier(q));
    if q.phase == Phase::Defer {
        s.push_str(" defer");
    }
    for (key, value) in &q.attributes {
        let _ = write!(s, " with {key}={value:?}");
    }
    match (q.target, &q.resolved) {
        (Some(k), _) => {
            let _ = write!(s, " -> #{k}");
        }
        (None, Some(p)) => {
            let _ = write!(s, " -> {} (not loaded)", id(p));
        }
        (None, None) => s.push_str(" -> (unresolved)"),
    }
    s
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use torajs_core::modules::record::{ImportEntry, IndirectExport, LocalExport};

    use super::*;

    fn req(spec: Option<&str>, kind: RequestKind, target: Option<u32>) -> Request {
        Request {
            specifier: spec.map(str::to_string),
            kind,
            phase: Phase::Evaluation,
            attributes: Vec::new(),
            resolved: target.map(|_| PathBuf::from("/p/a.ts")),
            target,
        }
    }

    #[test]
    fn renders_every_field() {
        let mut deferred = req(Some("./a.ts"), RequestKind::Import, Some(1));
        deferred.phase = Phase::Defer;
        deferred.attributes = vec![("type".into(), "json".into())];
        let main = ModuleRecord {
            path: PathBuf::from("/p/main.ts"),
            requested: vec![
                req(Some("./a.ts"), RequestKind::Import, Some(1)),
                req(None, RequestKind::DynamicImport, None),
                req(Some("./gone.cjs"), RequestKind::Require, None),
                deferred,
            ],
            imports: vec![ImportEntry {
                request: 0,
                import_name: None,
                local: "ns".into(),
            }],
            local_exports: vec![LocalExport {
                export_name: "y".into(),
                local: "x".into(),
            }],
            indirect_exports: vec![IndirectExport {
                export_name: "b".into(),
                request: 0,
                import_name: Some("a".into()),
            }],
            star_exports: vec![0],
            post_order: 1,
            ..ModuleRecord::default()
        };
        let a = ModuleRecord {
            path: PathBuf::from("/p/a.ts"),
            has_tla: true,
            scc: 1,
            ..ModuleRecord::default()
        };
        let t = ModuleTable {
            records: vec![main, a],
            walk_order: vec![PathBuf::from("/p/a.ts")],
            walk_scc: None,
        };
        let want = "\
modules: 2 (an import.defer() call reads as import(), in the evaluation phase)
#0 ./main.ts esm post=1 scc=#0
  request \"./a.ts\" import -> #1
  request <computed> import() -> (unresolved)
  request \"./gone.cjs\" require -> (unresolved)
  request \"./a.ts\" import defer with type=\"json\" -> #1
  import * from \"./a.ts\" as ns
  export x as y
  export a from \"./a.ts\" as b
  export * from \"./a.ts\"
#1 ./a.ts esm post=0 scc=#1 tla
walk order: ./a.ts
reconcile: order agrees; components skipped (import defer)
only in table: (none)
only in walk: (none)
";
        assert_eq!(render(&t, Path::new("/p")).unwrap(), want);
    }
}
