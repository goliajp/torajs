//! Which instance of an ancestor a class instance inherits its slots
//! from.
//!
//! `class A extends Box<number>` inherits `Box<number>`'s `get`, and
//! `class W<U> extends Box<U[]>` minted for `number` inherits
//! `Box<number[]>`'s: the ancestor's instance is the written heritage
//! arguments with the subclass's own arguments substituted in, one
//! hop at a time. Monomorphization queues those instances
//! (`check_monomorph_vtable_seed`) and the vtable rows look them up
//! under the same spelling (`populate_vtables`).

use std::collections::HashMap;

use crate::ast::Ast;
use crate::ast::type_ann::kw;

/// `parent`'s type-argument annotations for an instance of `c` minted
/// under `anns` (`c`'s own type params, in order). An argument that
/// passes one of `c`'s params straight through keeps its lane
/// spelling (`f64`, `__cls(`), so an identity heritage names the
/// same instance as the row's own suffix; any other argument is the
/// written heritage argument substituted (`parent_subst`) and spelled
/// by `canon` the way a call site's instance would be. Empty when
/// `parent` takes no type params.
pub(crate) fn parent_anns(
    ast: &Ast,
    canon: &dyn Fn(&str) -> String,
    c: &str,
    parent: &str,
    anns: &[String],
) -> Vec<String> {
    let tps = ast.class_type_params.get(c).map_or(&[][..], Vec::as_slice);
    let written = ast.class_parent_type_args.get(c);
    let subst: Vec<(String, String)> = tps
        .iter()
        .zip(anns)
        .map(|(tp, a)| (tp.clone(), super::instance::lane_free(a)))
        .collect();
    crate::ast::accessor_lookup::parent_subst(ast, c, parent, &subst)
        .into_iter()
        .enumerate()
        .map(|(i, (_, arg))| {
            let raw = written
                .and_then(|w| w.get(i))
                .map_or(kw::ANY, String::as_str);
            match tps.iter().position(|tp| tp == raw) {
                Some(j) if j < anns.len() => anns[j].clone(),
                _ => canon(&arg),
            }
        })
        .collect()
}

/// Every instance a body was minted for, by the generic body's name
/// and the type-argument annotations (`("__cm_Box__get", ["f64"])` →
/// `__cm_Box__get$$_f64`).
pub(crate) struct MonoIndex(HashMap<(String, Vec<String>), String>);

impl MonoIndex {
    pub(crate) fn new(ast: &Ast) -> Self {
        MonoIndex(
            ast.mono_type_args
                .iter()
                .filter_map(|(mono, anns)| {
                    let (generic, _) = mono.split_once("$$")?;
                    Some(((generic.to_string(), anns.clone()), mono.clone()))
                })
                .collect(),
        )
    }

    pub(crate) fn get(&self, generic: &str, anns: &[String]) -> Option<&String> {
        self.0.get(&(generic.to_string(), anns.to_vec()))
    }
}

/// The type-argument annotations the vtable row `row` was minted
/// under (`Box$$_f64` → `["f64"]`): empty for a non-generic class,
/// `None` for a generic class's own unminted row.
pub(crate) fn row_anns(ast: &Ast, row: &str) -> Option<Vec<String>> {
    let (c, minted) = match row.split_once("$$") {
        Some((c, _)) => (c, true),
        None => (row, false),
    };
    let n = ast.class_type_params.get(c).map_or(0, Vec::len);
    if n == 0 {
        return Some(Vec::new());
    }
    if !minted {
        return None;
    }
    let anns = ast.mono_type_args.get(&format!("__new_{row}"))?;
    Some(anns.iter().take(n).cloned().collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `Box<T>`, `Loud<T> extends Box<T>`, `W<U> extends Box<U[]>`,
    /// `A extends Box<number>`, `Bare extends Box`.
    fn chain() -> Ast {
        let mut ast = Ast::default();
        for (c, p) in [
            ("Box", None),
            ("Loud", Some("Box")),
            ("W", Some("Box")),
            ("A", Some("Box")),
            ("Bare", Some("Box")),
        ] {
            ast.class_parents
                .insert(c.to_string(), p.map(str::to_string));
        }
        for (c, tp) in [("Box", "T"), ("Loud", "T"), ("W", "U")] {
            ast.class_type_params
                .insert(c.to_string(), vec![tp.to_string()]);
        }
        for (c, a) in [("Loud", "T"), ("W", "U[]"), ("A", "number")] {
            ast.class_parent_type_args
                .insert(c.to_string(), vec![a.to_string()]);
        }
        ast.mono_type_args
            .insert("__new_Loud$$_f64".to_string(), vec!["f64".to_string()]);
        ast
    }

    fn up(ast: &Ast, c: &str, anns: &[&str]) -> Vec<String> {
        let roots = super::super::instance::InstanceRoots::new(ast);
        let anns: Vec<String> = anns.iter().map(|a| a.to_string()).collect();
        parent_anns(ast, &|a| roots.canon(a), c, "Box", &anns)
    }

    #[test]
    fn a_pass_through_argument_keeps_its_lane_spelling() {
        // the same instance the row's own `$$_f64` suffix names
        assert_eq!(up(&chain(), "Loud", &["f64"]), ["f64"]);
    }

    #[test]
    fn a_non_generic_heir_names_its_written_instance() {
        assert_eq!(up(&chain(), "A", &[]), ["number"]);
        // no written arguments: the transpiled-JS reading, `any`
        assert_eq!(up(&chain(), "Bare", &[]), ["any"]);
    }

    #[test]
    fn a_reshaping_heritage_substitutes_the_ts_type() {
        assert_eq!(up(&chain(), "W", &["f64"]), ["number[]"]);
    }

    #[test]
    fn a_row_reads_its_arguments_off_its_factory() {
        let ast = chain();
        assert_eq!(row_anns(&ast, "Loud$$_f64"), Some(vec!["f64".to_string()]));
        assert_eq!(row_anns(&ast, "A"), Some(Vec::new()));
        assert_eq!(row_anns(&ast, "Loud"), None);
    }
}
