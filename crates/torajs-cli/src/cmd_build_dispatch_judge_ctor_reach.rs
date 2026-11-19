//! Whether a builtin constructor cell can reach the any world: through
//! a `constructor` read, a runtime-keyed property read, or a class whose
//! heritage is a builtin constructor (its [[Prototype]] is that cell).
//!
//! A builtin constructor value owns the namespace statics of its
//! family (`Object.keys`, `Array.of`, `Number.isInteger`), and a
//! static called off it (`O.keys(x)` with `O = o.constructor`) mints
//! its cell through the ns-static seam. The compiler-emitted ways to
//! hold such a value — the bare `Object` ident read, a namespace or
//! globalThis object — are visible to the scan by symbol. The
//! runtime hands one out from inside too: every builtin prototype has
//! an own `constructor` (§20.1.3.1 and its family), so a read of that
//! key off any object, array, number, string or function answers the
//! interned constructor cell without the user `.o` naming any
//! constructor symbol.
//!
//! Such a read needs the key `"constructor"` as a runtime string. A
//! program either spells it (a string literal instruction, whatever
//! syntax carried it: `o.constructor`, `o["constructor"]`,
//! `Reflect.get(o, "constructor")`, a destructuring pattern), or
//! computes a key at run time and reads with it, or reads the
//! descriptor bag that holds the value under that key. The scan
//! answers true for a descriptor bag, and for a spelled or a run-time
//! key unless every answer read with it stays with benign uses
//! ([`crate::cmd_build_dispatch_judge_ctor_uses`]).
//!
//! The other runtime handout is a class heritage: `class A extends
//! Array` links the class object's [[Prototype]] to the interned
//! Array cell at register time (§15.7.14 step 8.a), so
//! `Object.getPrototypeOf(A)`, `Reflect.getPrototypeOf(A)`,
//! `A.__proto__` and an inherited static read (`(A as any).of(1)`)
//! all answer it with no `constructor` key anywhere. The register
//! call names the builtin parent's tag as a constant, so a
//! non-negative one keeps the seam. The prototype readers themselves
//! need no entry: a builtin cell becomes some object's [[Prototype]]
//! only through that link or through a ctor value the program
//! already holds (the typed-array ctors' own %TypedArray% parent
//! included).

use std::cell::OnceCell;
use std::collections::{HashMap, HashSet};

use torajs_core::ssa::{Function, InstKind, Module, Operand, Type, ValueId};

use crate::cmd_build_dispatch_judge_coerce_hooks::HookPremise;
use crate::cmd_build_dispatch_judge_ctor_uses::{GOPD, KEYED_READERS, Use, use_lists};
use crate::cmd_build_dispatch_judge_unit::UnitReads;

/// Readers that hand out every own property or answer a constructor
/// directly — any call may surface a constructor cell.
pub(crate) const OPEN_READERS: [&str; 3] = [
    "__torajs_anyv_get_property_descriptors",
    // typed `f.constructor` on a closure or on a declared function's
    // bare value answers the builtin constructor cell of its flavor
    "__torajs_closure_ctor_value",
    "__torajs_fnprops_ctor_value",
];

/// The any-lane keyed read that answers the tag and leaves the value
/// in the slot its third operand points at.
pub(crate) const GET_PAIR: &str = "__torajs_any_member_get_pair";

/// The box a literal key takes into the any world (`super.m`).
pub(crate) const BOX_STR: &str = torajs_unit_build::link_facts::BOX_STR;

/// The class register entry and the operand index of its builtin
/// parent tag (`-1` when the heritage is not a builtin).
pub(crate) const CLASS_REGISTER: (&str, usize) = ("__torajs_anyv_class_register", 4);

/// True when the program, a unit's code placed in it (`unit`)
/// included, can read a builtin constructor cell off a value (see the
/// module doc). `diag` names the first reason.
pub(crate) fn ctor_cell_reachable(
    module: &Module,
    live: &[bool],
    unit: &UnitReads,
    diag: bool,
) -> bool {
    if unit.flags.ctor_cell {
        return true;
    }
    let ctor_ids = crate::cmd_build_dispatch_judge_ctor_uses::ctor_key_ids(module);
    let premise = HookPremise::default();
    let hooks_fixed = || !unit.hooks_open() && premise.holds(module, live, diag);
    for f in crate::cmd_build_dispatch_judge_callee::live_funcs(module, live) {
        if let Some(why) = crate::cmd_build_dispatch_judge_ctor_uses::ctor_read_escape(
            module,
            f,
            &ctor_ids,
            &hooks_fixed,
        ) {
            if diag {
                eprintln!(
                    "[judge] ns-world: {} reads a constructor into {why}",
                    f.name
                );
            }
            return true;
        }
        let fixed_keys = fixed_keys(module, f);
        let mut answers = HashSet::new();
        let uses = OnceCell::new();
        for b in &f.blocks {
            for inst in &b.insts {
                let InstKind::Call(fid, args) = &inst.kind else {
                    continue;
                };
                let name = module.funcs[fid.0 as usize].name.as_str();
                if name == CLASS_REGISTER.0
                    && !matches!(args.get(CLASS_REGISTER.1), Some(Operand::ConstI64(t)) if *t < 0)
                {
                    if diag {
                        eprintln!("[judge] ns-world: {} registers a builtin heir", f.name);
                    }
                    return true;
                }
                let runtime_key = (KEYED_READERS.contains(&name) || name == GET_PAIR)
                    && !args.get(1).is_some_and(|k| {
                        symbol(f, k) || matches!(k, Operand::Value(v) if fixed_keys.contains(v))
                    });
                // a descriptor bag holds the constructor under `value`,
                // which a fixed-key read then takes out
                if OPEN_READERS.contains(&name) || (runtime_key && name == GOPD) {
                    if diag {
                        eprintln!("[judge] ns-world: {} calls {name}", f.name);
                    }
                    return true;
                }
                if runtime_key {
                    answers.extend(inst.result);
                }
                // the pair read answers the tag and leaves the value in
                // its slot: every load of that slot is an answer too
                if runtime_key && name == GET_PAIR {
                    let Some(loads) = args
                        .get(2)
                        .and_then(|s| slot_loads(module, f, uses.get_or_init(|| use_lists(f)), s))
                    else {
                        if diag {
                            eprintln!("[judge] ns-world: {} hands out a pair slot", f.name);
                        }
                        return true;
                    };
                    answers.extend(loads);
                }
            }
        }
        if answers.is_empty() {
            continue;
        }
        if let Some(why) = crate::cmd_build_dispatch_judge_ctor_uses::runtime_key_escape(
            module,
            f,
            answers,
            &hooks_fixed,
        ) {
            if diag {
                eprintln!(
                    "[judge] ns-world: {} reads a runtime key into {why}",
                    f.name
                );
            }
            return true;
        }
    }
    false
}

/// The values `f` loads from the pair read's value slot; None unless
/// the slot is one stack slot (an `alloca`, defined once) whose every
/// other use is a pair read's slot operand.
pub(crate) fn slot_loads(
    module: &Module,
    f: &Function,
    uses: &HashMap<ValueId, Vec<Use>>,
    slot: &Operand,
) -> Option<Vec<ValueId>> {
    let Operand::Value(slot) = slot else {
        return None;
    };
    let mut defs = (f.blocks.iter().flat_map(|b| &b.insts)).filter(|i| i.result == Some(*slot));
    let (Some(def), None) = (defs.next(), defs.next()) else {
        return None;
    };
    if !matches!(def.kind, InstKind::Alloca(_)) {
        return None;
    }
    let as_slot = Operand::Value(*slot);
    let mut loads = Vec::new();
    for &(bi, ii) in uses.get(slot).map_or(&[][..], Vec::as_slice) {
        let inst = &f.blocks[bi].insts[ii?];
        match &inst.kind {
            InstKind::Load(_, at, _) if *at == as_slot => loads.extend(inst.result),
            InstKind::Call(fid, args)
                if module.funcs[fid.0 as usize].name == GET_PAIR
                    && args.iter().position(|a| *a == as_slot) == Some(2)
                    && args.iter().filter(|a| **a == as_slot).count() == 1 => {}
            _ => return None,
        }
    }
    Some(loads)
}

/// True for a symbol: a symbol key is its own property key, never the
/// string `"constructor"`.
pub(crate) fn symbol(f: &Function, op: &Operand) -> bool {
    matches!(op, Operand::Value(v) if f.value_type(*v) == Type::Symbol)
}

/// The values of `f` that cannot be a runtime `"constructor"`: string
/// literals and their boxes (both judged by the literal walk, which
/// takes the box as an escape of the literal), boxed scalars
/// (`box_any` tags other than 4, the heap pointer), the boxes of
/// symbols, and the any constants (a number, or a string of at most
/// five bytes held in the box itself).
pub(crate) fn fixed_keys(module: &Module, f: &Function) -> HashSet<ValueId> {
    let insts = || f.blocks.iter().flat_map(|b| &b.insts);
    let lits: HashSet<ValueId> = (insts())
        .filter(|i| matches!(i.kind, InstKind::StaticStrRef(_) | InstKind::StringRef(_)))
        .filter_map(|i| i.result)
        .collect();
    let mut fixed_keys = HashSet::new();
    for inst in insts() {
        let fixed = match &inst.kind {
            InstKind::StaticStrRef(_) | InstKind::StringRef(_) => true,
            InstKind::BoxAny(tag, v) => *tag != 4 || symbol(f, v),
            InstKind::IntToPtr(Operand::ConstI64(_)) => true,
            InstKind::Call(fid, args) => match module.funcs[fid.0 as usize].name.as_str() {
                "__torajs_anyv_box_from_pair" => args.get(1).is_some_and(|k| symbol(f, k)),
                BOX_STR => matches!(args.first(), Some(Operand::Value(v)) if lits.contains(v)),
                _ => false,
            },
            _ => false,
        };
        if let (true, Some(r)) = (fixed, inst.result) {
            fixed_keys.insert(r);
        }
    }
    fixed_keys
}
