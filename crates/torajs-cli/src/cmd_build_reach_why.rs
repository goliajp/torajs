//! Why the reach walk keeps a body: a diagnosis of the walk
//! [`crate::cmd_build_twin_rows::rows_reached`] ends with.
//!
//! `TORAJS_REACH_WHY=<substr>[,<substr>...]` prints, for every reached
//! body whose name contains one of the substrings, the first chain of
//! reasons from it back to a root.
//!
//! `TORAJS_REACH_CUT=<item>[,<item>...]` prints the bodies that stay
//! unreached when the walk is redone without some roots and edges: an
//! item `rows`, `vtables`, `suspend` drops that kind of root, any
//! other item drops every edge out of the body of that name.

use torajs_core::ssa::Module;
use torajs_core::ssa::reach::{Reach, Why};

pub(crate) fn print(module: &Module, walk: &Reach) {
    if let Some(pats) = std::env::var_os("TORAJS_REACH_WHY") {
        print_why(module, walk, &pats.to_string_lossy());
    }
    if let Some(cut) = std::env::var_os("TORAJS_REACH_CUT") {
        print_cut(module, walk, &cut.to_string_lossy());
    }
}

fn root_label(module: &Module, why: Why) -> String {
    match why {
        Why::From(i) => module.funcs[i].name.to_string(),
        Why::Root(r) => format!("[root: {r}]"),
        Why::Vtable(v) => {
            let c = &module.vtable_globals[v].class_name;
            format!("[root: vtable slot of {c}]")
        }
        Why::Row(r) => {
            let c = &module.class_layouts[r].class_name;
            format!("[root: method row {r} of {c}]")
        }
    }
}

fn print_why(module: &Module, walk: &Reach, pats: &str) {
    let pats: Vec<&str> = pats.split(',').filter(|p| !p.is_empty()).collect();
    let name = |i: usize| module.funcs[i].name.as_str();
    for i in (0..module.funcs.len()).filter(|&i| walk.reaches(i)) {
        if !pats.iter().any(|p| name(i).contains(p)) {
            continue;
        }
        let mut line = String::new();
        for (j, why) in walk.why_chain(i) {
            line.push_str(name(j));
            line.push_str(" <- ");
            if !matches!(why, Why::From(_)) {
                line.push_str(&root_label(module, why));
            }
        }
        eprintln!("[reach-why] {line}");
    }
}

fn print_cut(module: &Module, walk: &Reach, items: &str) {
    let items: Vec<&str> = items.split(',').filter(|p| !p.is_empty()).collect();
    let (seeds, edges) = walk.seeds_and_edges();
    let n = module.funcs.len();
    let cut_node = |i: usize| items.contains(&module.funcs[i].name.as_str());
    let cut_seed = |why: &Why| match why {
        Why::Row(_) => items.contains(&"rows"),
        Why::Vtable(_) => items.contains(&"vtables"),
        Why::Root("suspend frame") => items.contains(&"suspend"),
        _ => false,
    };
    let mut seen = vec![false; n];
    let mut stack: Vec<usize> = (seeds.iter())
        .filter(|(_, w)| !cut_seed(w))
        .map(|(i, _)| *i)
        .collect();
    while let Some(i) = stack.pop() {
        if i >= n || seen[i] {
            continue;
        }
        seen[i] = true;
        if !cut_node(i) {
            stack.extend(edges[i].iter().copied());
        }
    }
    let freed: Vec<usize> = (0..n).filter(|&i| walk.reaches(i) && !seen[i]).collect();
    for &i in &freed {
        eprintln!("[reach-cut] freed: {}", module.funcs[i].name);
    }
    eprintln!("[reach-cut] {} bodies freed", freed.len());
}
