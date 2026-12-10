//! Containers of split products for the owned-elements census
//! ([`super::let_owned_elems`]): `const rows: string[][] = []` filled
//! with `rows[i] = parts` or `rows.push(parts)`.
//!
//! Storing a product into an element of such a container used to be
//! an escape, so the product was materialized at its declaration and
//! every read of it in the loop walked owned copies. The container's
//! element is instead given a name of its own — its element class —
//! and connected to the stored names by the alias edges
//! [`super::let_owned_elems_alias`] already draws, so the container
//! is declared `Arr<Arr<Substr>>` and the store shares the block.
//!
//! A container is admitted on shape: an array-of-string-arrays
//! annotation, an empty `[]` init, one declaration, no other binder of
//! the name, not promoted to a data global and not exported. Its
//! element class is then walked like any other member, with the only
//! uses of the container that keep it: `C.length`, `C[e].length`,
//! `C[e] = M`, a store by the container's own `push`, `unshift`,
//! `fill` or `splice` whose stored arguments are each `[]` or `M`
//! (`fill` and `splice` only with their value dropped), with `M` a
//! connectable name, and `const r = C[e]` (an alias edge). Any other use of the
//! container — a bare value, another method, a length store, a nested
//! element write — poisons the class, and so does an occurrence of
//! the container the statement walk never reached (a class body the
//! walk does not enter), so the census falls back to today's
//! verdicts.

use std::cell::RefCell;
use std::collections::HashSet;
use std::ops::Range;

use super::let_owned_elems_names::AliasNames;
use super::{Ast, Expr, ExprId, Stmt};
use crate::num_width::container_methods::{stores, written_positions};

/// An array of owned-string arrays.
pub(super) fn is_nest_ann(ann: Option<&str>) -> bool {
    matches!(
        ann,
        Some("string[][]" | "Array<string[]>" | "Array<Array<string>>")
    )
}

/// Admit the containers among the declarations `collect_names` saw
/// with a nested annotation, and count each element class as one
/// declaration so the class settles like any other name.
pub(super) fn admit_containers(ast: &Ast, names: &mut AliasNames) {
    let exported = exported_names(ast);
    let admitted: Vec<String> = names
        .nest_shaped
        .iter()
        .filter(|(n, init)| {
            matches!(ast.get_expr(*init), Expr::Array(els) if els.is_empty())
                && names.let_counts.get(n) == Some(&1)
                && !names.foreign.contains(n)
                && !names.promoted.contains(n)
                && !exported.contains(n)
        })
        .map(|(n, _)| n.clone())
        .collect();
    for c in admitted {
        // a NUL never spells an identifier, so the name is the class's own
        let class = format!("{c}\u{0}[]");
        names.let_counts.insert(class.clone(), 1);
        names.containers.insert(c, class);
    }
}

fn exported_names(ast: &Ast) -> HashSet<String> {
    let mut out = HashSet::new();
    for s in &ast.stmts {
        if let Stmt::ExportDecl { inner, named, .. } = s {
            for (n, alias) in named {
                out.insert(n.clone());
                out.extend(alias.clone());
            }
            if let Some(inner) = inner.as_deref() {
                for t in super::stmts_flat(std::slice::from_ref(inner)) {
                    if let Stmt::LetDecl { name, .. } = t {
                        out.insert(name.clone());
                    }
                }
            }
        }
    }
    out
}

fn container<'a>(ast: &Ast, names: &'a AliasNames, eid: ExprId) -> Option<&'a str> {
    match ast.get_expr(eid) {
        Expr::Ident(c) => names.containers.get(c).map(String::as_str),
        _ => None,
    }
}

/// `C[e]` with `C` an admitted container: the name of its element
/// class.
pub(super) fn element_class<'a>(ast: &Ast, names: &'a AliasNames, eid: ExprId) -> Option<&'a str> {
    match ast.get_expr(eid) {
        Expr::Index { obj, .. } => container(ast, names, *obj),
        _ => None,
    }
}

/// `R.m(args)` with `m` a method that stores some of its arguments,
/// as they are, into the elements of the receiver itself (push,
/// unshift, fill, splice): the receiver, the method, the arguments and
/// the positions of the stored ones. A product-writing method
/// (`toSpliced`, `with`) leaves the receiver as it was, and `concat`
/// stores no position as it is.
fn elem_store<'a>(
    ast: &'a Ast,
    e: &'a Expr,
) -> Option<(ExprId, &'a str, &'a [ExprId], Range<usize>)> {
    let Expr::Call { callee, args } = e else {
        return None;
    };
    let Expr::Member { obj, name } = ast.get_expr(*callee) else {
        return None;
    };
    stores(name).filter(|s| s.array_elems && s.in_place)?;
    Some((*obj, name, args, written_positions(ast, name, args)))
}

/// Hand `f` each slot a node stores a bare value into, by name, and the
/// value: `t = v`, `C[e] = v`, and every stored argument of `C.push`,
/// `C.unshift`, `C.fill(v, ...)` and `C.splice(i, n, ...)`, the last
/// only when some container was admitted. An empty `[]` among those
/// needs no class of its own, so it gives no edge.
pub(super) fn edge_slot<'a>(
    ast: &'a Ast,
    names: &'a AliasNames,
    e: &'a Expr,
    mut f: impl FnMut(&'a str, ExprId),
) {
    match e {
        Expr::Assign { target, value } => match ast.get_expr(*target) {
            Expr::Ident(t) => f(t.as_str(), *value),
            _ => element_class(ast, names, *target)
                .into_iter()
                .for_each(|c| f(c, *value)),
        },
        _ if names.containers.is_empty() => {}
        _ => {
            if let Some((obj, _, args, written)) = elem_store(ast, e)
                && let Some(c) = container(ast, names, obj)
            {
                args[written]
                    .iter()
                    .filter(|a| !is_empty_array(ast, **a))
                    .for_each(|a| f(c, *a));
            }
        }
    }
}

fn is_empty_array(ast: &Ast, eid: ExprId) -> bool {
    matches!(ast.get_expr(eid), Expr::Array(els) if els.is_empty())
}

/// The walk of one container's element class: the container's name,
/// the class's, and every occurrence of the container the walk ruled
/// on.
pub(super) struct Nest<'a> {
    pub c: &'a str,
    pub class: &'a str,
    pub seen: RefCell<HashSet<ExprId>>,
}

impl Nest<'_> {
    fn is_c(&self, ast: &Ast, e: ExprId) -> bool {
        let hit = matches!(ast.get_expr(e), Expr::Ident(n) if n == self.c);
        if hit {
            self.seen.borrow_mut().insert(e);
        }
        hit
    }

    /// `C[e]`: its index.
    fn element(&self, ast: &Ast, e: ExprId) -> Option<ExprId> {
        match ast.get_expr(e) {
            Expr::Index { obj, index } if self.is_c(ast, *obj) => Some(*index),
            _ => None,
        }
    }

    /// `C.m` or `C[e].m`: a property of the container or of one element.
    fn touches(&self, ast: &Ast, e: ExprId) -> bool {
        match ast.get_expr(e) {
            Expr::Member { obj, .. } => self.is_c(ast, *obj) || self.element(ast, *obj).is_some(),
            _ => false,
        }
    }

    /// Every occurrence of the container in the program was ruled on.
    pub(super) fn all_seen(&self, ast: &Ast) -> bool {
        let seen = self.seen.borrow();
        ast.exprs.iter().enumerate().all(|(i, e)| {
            !matches!(e, Expr::Ident(n) if n == self.c) || seen.contains(&ExprId(i as u32))
        })
    }
}

/// Rule on a node that names the container, for the walk of its
/// element class; None leaves the node to the ordinary walk. `alias`
/// asks whether a bare value is an edge into a named slot, `walk`
/// rules on a child.
pub(super) fn container_use(
    ast: &Ast,
    eid: ExprId,
    n: &Nest<'_>,
    alias: &dyn Fn(&str, ExprId) -> bool,
    walk: &dyn Fn(ExprId) -> bool,
) -> Option<bool> {
    match ast.get_expr(eid) {
        Expr::Ident(x) if x == n.c => Some(true),
        Expr::Closure { captures, .. } if captures.iter().any(|x| x == n.c) => Some(true),
        Expr::Assign { target, .. } | Expr::PostIncr { target, .. } if n.touches(ast, *target) => {
            Some(true)
        }
        Expr::Delete { expr } if n.touches(ast, *expr) => Some(true),
        Expr::Assign { target, value } => {
            let index = n.element(ast, *target)?;
            Some(!alias(n.class, *value) || walk(index) || walk(*value))
        }
        Expr::Member { obj, name } if n.is_c(ast, *obj) => Some(name != "length"),
        Expr::Member { obj, name } => {
            let index = n.element(ast, *obj)?;
            Some(name != "length" || walk(index))
        }
        Expr::Call { .. } => store_call(ast, eid, n, alias, walk, false),
        _ => None,
    }
}

/// [`container_use`] for the expression of an expression statement,
/// whose value is dropped: a store whose answer is the container or
/// the removed elements hands nothing on there.
pub(super) fn container_stmt_use(
    ast: &Ast,
    eid: ExprId,
    n: &Nest<'_>,
    alias: &dyn Fn(&str, ExprId) -> bool,
    walk: &dyn Fn(ExprId) -> bool,
) -> Option<bool> {
    store_call(ast, eid, n, alias, walk, true)
}

/// A store into the container by one of its own methods: kept when
/// every stored argument is an empty `[]` or an edge into the element
/// class, and no other argument poisons. `push` and `unshift` answer
/// the new length (§23.1.3.23, §23.1.3.37), so their value may go
/// anywhere; `fill` answers the container itself (§23.1.3.7) and
/// `splice` an array of the removed elements (§23.1.3.31), so theirs
/// is a name of the container or of its elements the walk cannot
/// follow, and only a `dropped` value keeps them.
fn store_call(
    ast: &Ast,
    eid: ExprId,
    n: &Nest<'_>,
    alias: &dyn Fn(&str, ExprId) -> bool,
    walk: &dyn Fn(ExprId) -> bool,
    dropped: bool,
) -> Option<bool> {
    let (obj, name, args, written) = elem_store(ast, ast.get_expr(eid))?;
    if !n.is_c(ast, obj) {
        return None;
    }
    if !dropped && !answers_length(name) {
        return Some(true);
    }
    let kept = args.iter().enumerate().all(|(i, a)| {
        if !written.contains(&i) {
            !walk(*a)
        } else {
            is_empty_array(ast, *a) || (alias(n.class, *a) && !walk(*a))
        }
    });
    Some(!kept)
}

fn answers_length(name: &str) -> bool {
    matches!(name, "push" | "unshift")
}

/// `const r = C[e]` (unwrapped): an alias edge into the element class,
/// for the walk of that class.
pub(super) fn let_use(
    ast: &Ast,
    name: &str,
    init: ExprId,
    n: &Nest<'_>,
    alias: &dyn Fn(&str, ExprId) -> bool,
    walk: &dyn Fn(ExprId) -> bool,
) -> Option<bool> {
    let index = n.element(ast, init)?;
    Some(!alias(name, init) || walk(index))
}

#[cfg(test)]
mod tests {
    use crate::ast::{Expr, Stmt};
    use crate::lexer::tokenize;
    use crate::parser::parse;

    /// Run the census on `src`: does the container `rows` hold views,
    /// and how many split products are still listed as owned.
    fn census(src: &str) -> (bool, usize) {
        let tokens = tokenize(src).expect("lex");
        let mut ast = parse(src, &tokens).expect("parse");
        crate::ast::analyze_let_owned_elems(&mut ast, true);
        let rows = crate::ast::stmts_flat(&ast.stmts)
            .into_iter()
            .find_map(|s| match s {
                Stmt::LetDecl { name, init, .. } if name == "rows" => Some(*init),
                _ => None,
            })
            .expect("rows");
        let owned_splits = ast
            .let_owned_elem_inits
            .iter()
            .filter(|i| matches!(ast.get_expr(**i), Expr::Call { .. }))
            .count();
        (ast.view_slot_inits.contains_key(&rows), owned_splits)
    }

    const HEAD: &str = "const lines: string[] = ['a,b', 'c,d']\n\
                        const rows: string[][] = []\n\
                        for (let i = 0; i < 2; i++) rows.push([])\n";
    const STORE: &str = "for (let i = 0; i < 4; i++) {\n\
                         const parts = lines[i & 1].split(',')\n\
                         rows[i & 1] = parts\n\
                         }\n";

    fn with(tail: &str) -> (bool, usize) {
        census(&format!("{HEAD}{STORE}{tail}"))
    }

    #[test]
    fn element_store_and_aliased_read_keep_views() {
        let got = with(
            "const row = rows[1]\nconsole.log(rows.length + rows[0].length + row[0].length)\n",
        );
        assert_eq!(got, (true, 0));
    }

    #[test]
    fn push_of_a_product_keeps_views() {
        let got = census(&format!(
            "{HEAD}const p = lines[0].split(',')\nrows.push(p)\nconst r = rows[2]\nconsole.log(r.join('|'))\n"
        ));
        assert_eq!(got, (true, 0));
    }

    #[test]
    fn stores_by_the_containers_own_methods_keep_views() {
        for store in [
            "rows.unshift(p)",
            "rows.fill(p)",
            "rows.fill(p, 0, rows.length)",
            "rows.splice(rows.length, 0, p)",
            "rows.splice(1, 0, p, q)",
            "rows.push(p, q)",
            "rows.push(p, [])",
            "const n = rows.push(p)",
        ] {
            let got = census(&format!(
                "{HEAD}const p = lines[0].split(',')\nconst q = lines[1].split(',')\n{store}\n\
                 rows.splice(0, 1)\nconst r = rows[1]\nconsole.log(r.join('|'))\n"
            ));
            assert_eq!(got, (true, 0), "{store}");
        }
    }

    #[test]
    fn a_used_answer_of_fill_or_splice_poisons() {
        for store in [
            "const q = rows.fill(p)",
            "const gone = rows.splice(0, 1, p)",
            "throw rows.fill(p)",
            "const more = [p]\nrows.splice(0, 0, ...more)",
            "rows.push(p, rows)",
        ] {
            let got = census(&format!(
                "{HEAD}const p = lines[0].split(',')\n{store}\nconst r = rows[1]\nconsole.log(r.join('|'))\n"
            ));
            assert_eq!(got, (false, 1), "{store}");
        }
    }

    #[test]
    fn every_other_use_of_the_container_poisons() {
        for tail in [
            "console.log(rows)\n",
            "rows[0].push('z')\n",
            "rows[0][1] = 'z'\n",
            "rows.length = 1\n",
            "rows[0].length = 1\n",
            "for (const r of rows) console.log(r.length)\n",
            "console.log(rows[0].join('|'))\n",
            "console.log(rows[0][0])\n",
            "const q = rows.pop()\n",
            "rows.push(lines[0].split(','))\n",
            "rows[1] = []\n",
            "const r: any = rows[0]\n",
            "function f(): string[] { return rows[0] }\n",
        ] {
            assert_eq!(with(tail), (false, 1), "{tail}");
        }
    }

    #[test]
    fn a_written_alias_of_an_element_poisons() {
        assert_eq!(with("const row = rows[0]\nrow.push('z')\n"), (false, 1));
    }
}
