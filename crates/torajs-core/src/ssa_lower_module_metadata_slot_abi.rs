//! 507-02 — is the vtable actually callable?
//!
//! `populate_vtables` in the parent module builds the table; this
//! answers the one question the emitter needs of it. Split out rather
//! than added there because that file was already 437 lines and this
//! is a different question (build vs check), with its own two helpers.

use std::collections::HashMap;

use crate::ast::vtable_slot::instance::{Instance, InstanceRoots};
use crate::ssa::{self, Module};

/// A slot index within one population.
type SlotOf = (usize, String);
/// A slot row's machine shape and the body that set it.
type ShapeOf = (String, String);

/// Each (slot, population) row's first claimant — its shape and body
/// name — and each population's instance.
struct Claimed<'a> {
    rows: &'a HashMap<SlotOf, ShapeOf>,
    instances: &'a HashMap<String, Instance>,
}

/// 507-02 — one vtable slot, one ABI, per hierarchy. A
/// `CallIndirect` through slot `i` is emitted with the signature of a
/// SINGLE body — the base declarer at the call site — so if two rows
/// a call site can reach put bodies of different machine shapes in
/// that slot, one of them is entered under the wrong ABI: silently,
/// with the return value read back as whatever bits land in the
/// register the caller reads (the shape rotation 507 measured as
/// `-this.id` printing 4380426256).
///
/// "A call site can reach" is per hierarchy ROOT, not global: a
/// receiver can only ever wear a row from its own chain, so an
/// unrelated class that happens to declare the same method name fills
/// the shared slot with its own body under its own signature and no
/// site sees both. That is exactly the population `num_width::slot_abi`
/// unions, and this checks the table those unions were meant to make
/// callable — the only place that pass's idea of a slot and the
/// emitter's have to agree. Measured: silent on the whole case corpus,
/// and with `slot_unions` disabled it names the rotation-507 pair
/// (`__cm_Base__score` I64 vs `__cm_Other__score` F64).
///
/// The comparison is the machine shape (float / word / void per
/// position), not the SSA type: a receiver is `Obj(<own class>)` in
/// every row by construction, and two word-sized types in one slot
/// call the same way. A pair that agrees on shape but not on type is
/// a narrower question — see 507-06 — and is deliberately not fatal
/// here.
///
/// Loud rather than a degrade: a slot whose rows disagree has no
/// correct lowering, so the honest answer is to stop.
pub(crate) fn assert_vtable_slot_abi(
    ast: &crate::ast::Ast,
    module: &Module,
    fn_sig_ids: &HashMap<ssa::FuncId, ssa::SigId>,
) {
    let mut claimed: HashMap<SlotOf, ShapeOf> = HashMap::new();
    let n_methods = ast.method_index.len();
    let roots = InstanceRoots::new(ast);
    let mut instances: HashMap<String, Instance> = HashMap::new();
    for row in &module.vtable_globals {
        let inst = roots.of_row(&row.class_name);
        let own_root = inst.key.clone();
        instances.insert(own_root.clone(), inst);
        for (slot, fid) in row.fn_ids.iter().enumerate() {
            let Some(fid) = fid else { continue };
            // an interface slot is reached from receivers of every
            // hierarchy, so all of its rows share one shape
            let root = if slot < n_methods {
                own_root.clone()
            } else {
                String::new()
            };
            // A body with no interned signature is not reachable
            // through the indirect lane either: the call site's own
            // `fn_sig_ids` miss makes it fall back to a direct call.
            let Some(sig) = fn_sig_ids.get(fid).copied() else {
                continue;
            };
            let (params, ret) = &module.signatures[sig.0 as usize];
            let shape: String = params.iter().chain([ret]).map(abi_class).collect();
            let name = &module.funcs[fid.0 as usize].name;
            match claimed.get(&(slot, root.clone())) {
                Some((first_shape, first_name)) if *first_shape != shape => panic!(
                    "ssa-lower: vtable slot {slot} of hierarchy `{root}` holds two ABIs — \
                     `{first_name}` is {first_shape}, `{name}` is {shape}; one slot, one shape"
                ),
                Some(_) => {}
                None => {
                    claimed.insert((slot, root.clone()), (shape, name.clone()));
                }
            }
        }
    }
    let slots = Claimed {
        rows: &claimed,
        instances: &instances,
    };
    assert_shared_receivers(&roots, &slots);
    assert_dispatch_stub_abi(ast, &roots, module, fn_sig_ids, &slots);
}

/// Two instances of one generic root are one population again when a
/// receiver can hold both (`Box<any>` and `Box<number>`): the call
/// through it is emitted with one row's signature and can land on
/// the other's. Unless the two lay an argument out apart: every
/// receiver that can hold both is then an ambiguous view, whose slot
/// calls dispatch by name (`ssa_lower_pass_0_5::generic_views`).
fn assert_shared_receivers(roots: &InstanceRoots<'_>, slots: &Claimed<'_>) {
    let mut firsts: Vec<(&SlotOf, &ShapeOf)> = slots.rows.iter().collect();
    firsts.sort();
    for (i, ((slot, a), (a_shape, a_name))) in firsts.iter().enumerate() {
        for ((other_slot, b), (b_shape, b_name)) in &firsts[i + 1..] {
            if slot != other_slot || a_shape == b_shape {
                continue;
            }
            let (Some(x), Some(y)) = (slots.instances.get(a), slots.instances.get(b)) else {
                continue;
            };
            if !roots.shared(x, y) || roots.laid_apart(x, y) {
                continue;
            }
            panic!(
                "ssa-lower: vtable slot {slot} is reached by one receiver holding `{a}` or `{b}` — \
                 `{a_name}` is {a_shape}, `{b_name}` is {b_shape}; one slot, one shape"
            );
        }
    }
}

/// 508-06 — the `__dispatch_<M>` stub is the third thing in a slot,
/// and until now nothing compared its shape to the rows'.
///
/// It is lowered as a tag-switch over every owner's `__cm_<C>__<M>`
/// and it is what a chain method's Member-shape call sites enter, so
/// it shares the slot as surely as any row — `num_width::slot_abi`
/// unions their widths on exactly that reasoning. But its own
/// annotation came from the base owner's DECLARATION, read before the
/// unannotated bodies were given theirs, so it can disagree with rows
/// that all agree with each other. That is the shape the loop above
/// cannot see, because a stub is not a vtable row.
///
/// Global, not per hierarchy root: a dispatcher forwards to every
/// owner of the name it was minted for, so one stub answers for all
/// of them. Measured: silent on the whole case corpus once
/// `ast::vtable_slot` folds the stub into the return join. Except
/// across instances of one generic root: the stub minted for
/// `Box<number>` only ever forwards to `Box<number>`'s rows.
fn assert_dispatch_stub_abi(
    ast: &crate::ast::Ast,
    roots: &InstanceRoots<'_>,
    module: &Module,
    fn_sig_ids: &HashMap<ssa::FuncId, ssa::SigId>,
    slots: &Claimed<'_>,
) {
    for (fid, f) in module.funcs.iter().enumerate() {
        let Some(m) = f.name.strip_prefix("__dispatch_") else {
            continue;
        };
        let Some(sig) = fn_sig_ids.get(&ssa::FuncId(fid as u32)).copied() else {
            continue;
        };
        let (params, ret) = &module.signatures[sig.0 as usize];
        let shape: String = params.iter().chain([ret]).map(abi_class).collect();
        // A mono dispatcher (`__dispatch_area$$_number`) answers for
        // the bare name's owners too — the suffix rides the tail.
        let bare = m.split_once("$$").map(|(b, _)| b).unwrap_or(m);
        let own = ast
            .method_owners
            .get(bare)
            .and_then(|o| o.first())
            .map(|base| roots.instance(base, &f.name));
        for ((_, root), (row_shape, row_name)) in slots.rows {
            if !owns_method(module, row_name, bare) || *row_shape == shape {
                continue;
            }
            let row = slots.instances.get(root);
            // a row laid out apart from the stub's own instance is
            // reached only by name, as above
            if own
                .as_ref()
                .zip(row)
                .is_some_and(|(o, r)| roots.apart(o, r) || roots.laid_apart(o, r))
            {
                continue;
            }
            panic!(
                "ssa-lower: dispatcher `{}` is {shape} but slot row `{row_name}` of hierarchy                  `{root}` is {row_shape}; one slot, one shape",
                f.name
            );
        }
    }
}

/// Is `row_name` a `__cm_<C>__<m>` body for method `m`? The class
/// boundary is not parseable (a class name may itself contain `__`),
/// so the method is matched off the tail, with a mono row's `$$`
/// suffix dropped first.
fn owns_method(module: &Module, row_name: &str, m: &str) -> bool {
    let _ = module;
    let tail = row_name
        .split_once("$$")
        .map(|(b, _)| b)
        .unwrap_or(row_name);
    tail.strip_suffix(m)
        .is_some_and(|h| h.ends_with("__") && h.starts_with("__cm_"))
}

/// How a value of this type is passed: in a float register, in a
/// general register, or not at all.
fn abi_class(t: &ssa::Type) -> char {
    match t {
        ssa::Type::F64 => 'f',
        ssa::Type::Void => 'v',
        _ => 'w',
    }
}
