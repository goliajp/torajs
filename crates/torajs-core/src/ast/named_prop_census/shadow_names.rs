//! Which declared fields a program can write a value their slot has no
//! spelling for.
//!
//! A layout slot is typed; the spec's property takes any value. A write
//! the typed store cannot make — through a receiver the checker does
//! not know as the struct (`(p as any).a = v`, an `any` binding, a
//! computed key), or a typed store whose value is an any-lane value or
//! a `null` into a number slot — runs the runtime's [[Set]], which fits
//! what the slot can hold and parks the rest in the field's sidecar
//! behind `FLAG_OBJ_EXOTIC_FIELD`. A typed read of such a field has to
//! test that bit and answer the sidecar, so this census names the
//! fields the program can shadow; every other field keeps its bare
//! load. It needs the checker's types (the receiver's, the value's),
//! so it runs after checking, over every expression in the arena.
//!
//! The written value's type narrows the reach: a `number` fits an f64
//! slot, so a write whose value the checker knows as a number
//! (`counts[w] = n`) shadows only the slots of other types, and a
//! typed read of an optional `number` member keeps its f64 load.
//!
//! A cast from the any lane into an annotated layout
//! (`const p: Opt = JSON.parse(s)`) writes too: a `null` where the
//! layout has an optional `number` member goes to the sidecar the same
//! way (`super::cast_targets`).

use std::cell::OnceCell;
use std::collections::{HashMap, HashSet};

use super::accessor_names::{AccessorFieldNames, Reach};
pub(crate) use super::write_hit::{ClassShapes, value_fits};
use super::write_hit::{Hit, any_receiver, call, literal, spare, write};
use super::write_sites::candidates;
use crate::ast::{Ast, Expr, ExprId, PropKey};
use crate::check::{GenericAliasMap, Type};
use crate::ssa_lower_pass_0_5::arr_head_census::TwinBodies;
use names::Names;
pub use shadowed::ShadowedNames;
pub use slot_kind::SlotKind;
pub use store_sites::StoreSite;

pub(crate) mod classed;
mod names;
mod shadowed;
mod slot_kind;
pub(crate) mod store_sites;

impl AccessorFieldNames {
    /// Record which declared fields the program's writes can shadow.
    /// Runs after [`AccessorFieldNames::settle_key_reads`]: a program
    /// whose definer calls reach every name (a method picked by a
    /// computed key, `Reflect` held as a value) can reach `Reflect.set`
    /// the same way.
    pub fn settle_shadow_writes(
        ast: &mut Ast,
        expr_types: &HashMap<ExprId, Type>,
        classes: ClassShapes<'_>,
        mistyped: &ShadowedNames,
    ) {
        ast.accessor_field_names.shadowed.mistyped = mistyped.clone();
        let (optional_number, typed_optional) =
            super::optional_number_fields::names(ast, expr_types);
        ast.accessor_field_names.shadowed.optional_number = optional_number.clone();
        if ast.compiles_strings || matches!(ast.accessor_field_names.reach, Reach::All) {
            ast.accessor_field_names.shadowed.shadow = Reach::All;
            ast.accessor_field_names.shadowed.shadow_by_class = HashMap::new();
            return;
        }
        let fields = &ast.accessor_field_names;
        // the stores' receivers matter only to a heap member read the
        // checker retyped, which needs some name stored
        let program = ProgramWrites {
            keep_sites: !mistyped.stored.is_empty(),
            ..Default::default()
        };
        let mut names = writes(
            ast,
            expr_types,
            &optional_number,
            &|n| fields.may(n),
            &program,
            classes,
        );
        ast.accessor_field_names.shadowed.store_sites = std::mem::take(&mut names.sites);
        let stored = names.stored();
        names.take_any_fields(classes.structs);
        ast.accessor_field_names.shadowed.found = ShadowedNames::of_names(&names, &stored);
        // a cast reaches no optional member in a program that has none
        if typed_optional || !ast.optional_members.none() {
            let resolve = (classes.aliases, classes.generic_aliases);
            let out = cast_reach(ast, expr_types, resolve, &optional_number, &mut names);
            ast.accessor_field_names.shadowed.cast_leaves_members_out = out;
        }
        // a class-keyed store reaches the reads through the class types
        // that can hold an instance of its class; one the census keeps no
        // class for (a member the compiler mints) reaches its name
        let (classed, admitted) = classed::of(&names.classed);
        let by_class = classed::reached_reads(ast, &classed, &admitted);
        let unclassed = (names.classed.iter())
            .map(|(_, n)| n)
            .filter(|n| !by_class.contains_key(*n));
        let unknown = names.unknown.iter().chain(unclassed).cloned().collect();
        ast.accessor_field_names.shadowed.shadow = Names::reach(names.all_unknown, unknown);
        ast.accessor_field_names.shadowed.shadow_by_class = by_class;
        ast.accessor_field_names.shadowed.shadow_number =
            Names::reach(names.all_number, names.number);
    }
}

/// What the program's casts from the any lane add to `names`: the
/// optional `number` members a cast can write a `null` into; and
/// whether a cast can leave an optional member out of a cell.
fn cast_reach(
    ast: &Ast,
    expr_types: &HashMap<ExprId, Type>,
    resolve: (&HashMap<String, Type>, &GenericAliasMap),
    optional_number: &HashSet<PropKey>,
    names: &mut Names,
) -> bool {
    let casts = super::cast_targets::names(ast, expr_types, resolve, optional_number);
    names.unknown.extend(casts.number_names);
    let mut leaves_members_out = casts.optional;
    // a read that converts a shadowed field's value into its layout
    // is a cast too; the names it adds are optional `number`
    // members, which may name a layout field of another type
    loop {
        let reached =
            |k: &str| names.all_unknown || names.reaches(k) || ast.accessor_field_names.may(k);
        let conv = super::cast_targets::converted_fields(
            ast,
            expr_types,
            resolve,
            optional_number,
            &reached,
        );
        leaves_members_out |= conv.optional;
        if conv.number_names.is_subset(&names.unknown) {
            return leaves_members_out;
        }
        names.unknown.extend(conv.number_names);
    }
}

/// What the census reads off the program alone, whatever the types:
/// the expressions that may write a member, and the twin bodies. The
/// runs of one fixpoint over the program share it.
#[derive(Default)]
pub(crate) struct ProgramWrites<'a> {
    writes: OnceCell<Vec<ExprId>>,
    twins: OnceCell<TwinBodies<'a>>,
    /// Whether the census lists each store it counts
    /// (`store_sites::of`).
    keep_sites: bool,
}

/// Every write of the program, by the names it reaches. A
/// receiver-polymorphic twin's writes count like any other once the
/// twin can run: it types its receiver, parameters and locals `any`, so
/// its `t.m = v` is an any-lane [[Set]] onto whatever cell the caller
/// handed it, and the value is a number only when `write_kind` shows it
/// is one. A twin nothing enters (`TwinBodies::idle`) writes nothing.
/// That verdict reads which members the writes leave holding values of
/// any kind, so the census repeats while the set grows by a member some
/// verdict of the pass asked about. The receiver, the twin and the
/// layout facts a write needs are gathered on the first write that asks
/// for them.
fn writes<'a>(
    ast: &'a Ast,
    expr_types: &HashMap<ExprId, Type>,
    optional_number: &HashSet<PropKey>,
    accessor: &dyn Fn(&str) -> bool,
    program: &ProgramWrites<'a>,
    classes: ClassShapes<'_>,
) -> Names {
    // a literal writes only an optional `number` member
    let with_literals;
    let sites: &[ExprId] = match optional_number.is_empty() {
        true => program.writes.get_or_init(|| candidates(ast, false)),
        false => {
            with_literals = candidates(ast, true);
            &with_literals
        }
    };
    if sites.is_empty() {
        return Names::default();
    }
    // built only when some write's value needs its number-ness judged
    let layouts = OnceCell::new();
    // traced only when some write names a member through the any lane
    let origins = OnceCell::new();
    let origins = || origins.get_or_init(|| super::receiver_origin::Origins::of(ast, expr_types));
    // settled only when a write inside some twin names a member
    let dead_twins = OnceCell::new();
    let dead = |id: ExprId| {
        let twins = program.twins.get_or_init(|| TwinBodies::of(ast));
        twins.in_twin(id) && (dead_twins.get_or_init(|| twins.idle(expr_types))).contains(id)
    };
    // the verdict of each site, and the members it asked about while
    // `unknown` left them out: only a site that asked about a member a
    // pass adds can answer otherwise under the grown set
    let mut unknown: HashSet<String> = HashSet::new();
    let mut hits: Vec<Hit> = (0..sites.len()).map(|_| Hit::None).collect();
    let mut asked_by: Vec<Vec<String>> = vec![Vec::new(); sites.len()];
    let mut redo: Vec<usize> = (0..sites.len()).collect();
    loop {
        for &k in &redo {
            let asked = std::cell::RefCell::new(Vec::new());
            let facts = super::write_kind::Facts {
                ast,
                expr_types,
                layouts: &layouts,
                unknown: &unknown,
                asked: &asked,
                accessor,
                optional_number,
                classes,
            };
            hits[k] = verdict(&facts, &origins, &dead, sites[k]);
            asked_by[k] = asked.into_inner();
        }
        let mut names = Names::default();
        for (hit, &id) in hits.iter().zip(sites) {
            names.take(hit);
            if super::delete_hit::deletes(ast, id) {
                names.delete(hit);
            }
        }
        let added: Vec<&String> = (names.unknown_names())
            .filter(|n| !unknown.contains(*n))
            .collect();
        redo = (0..sites.len())
            .filter(|k| asked_by[*k].iter().any(|n| added.contains(&n)))
            .collect();
        if redo.is_empty() {
            if program.keep_sites {
                names.sites = store_sites::of(ast, expr_types, &hits, sites);
            }
            return names;
        }
        unknown.extend(added.into_iter().cloned());
    }
}

/// What the write site `id` reaches under `facts`: nothing when its
/// receiver spares the name or the site sits in an idle twin.
fn verdict<'o>(
    facts: &super::write_kind::Facts<'_, '_>,
    origins: &dyn Fn() -> &'o super::receiver_origin::Origins<'o>,
    dead: &dyn Fn(ExprId) -> bool,
    id: ExprId,
) -> Hit {
    let (ast, expr_types) = (facts.ast, facts.expr_types);
    let e = ast.get_expr(id);
    let (hit, target) = match e {
        Expr::Assign { target, value } => (write(facts, *target, Some(*value)), Some(*target)),
        Expr::PostIncr { target, .. } => (write(facts, *target, None), Some(*target)),
        Expr::Delete { expr } => (super::delete_hit::hit(facts, *expr), Some(*expr)),
        Expr::Call { callee, args } | Expr::OptCall { callee, args } => {
            (call(ast, expr_types, (id, *callee), args), None)
        }
        Expr::ObjectLit { fields } => (literal(expr_types, facts.optional_number, fields), None),
        // a bulk writer read as a value (`write_sites::escaped_bulk`)
        Expr::Member { .. } => (Hit::All(super::write_hit::Kind::Unknown), None),
        _ => (Hit::None, None),
    };
    if matches!(hit, Hit::None) {
        return Hit::None;
    }
    let recv = match (e, target) {
        (_, Some(t)) => any_receiver(ast, expr_types, t),
        (Expr::Call { callee, args } | Expr::OptCall { callee, args }, None) => args
            .first()
            .copied()
            .filter(|_| super::delete_hit::reflect_write(ast, *callee)),
        _ => None,
    };
    let hit = spare(origins, recv, hit);
    if matches!(hit, Hit::None) || dead(id) {
        return Hit::None;
    }
    hit
}

#[cfg(test)]
mod tests;
