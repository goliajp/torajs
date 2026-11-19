//! Collects every road of [`crate::cmd_build_dispatch_judge_code_entry`]
//! over the functions the link keeps and the unit functions placed into
//! the program, without stopping at the first one met: a later road
//! of a higher class must not hide behind an earlier one.

use std::collections::HashSet;

use torajs_core::ssa::{InstKind, Module, Operand, StringId, Terminator, ValueId};

use crate::cmd_build_dispatch_judge::MID_CARRIERS;
use crate::cmd_build_dispatch_judge_callee::{live_funcs, tail_method_slots};
use crate::cmd_build_dispatch_judge_code_entry::{
    ATTR_DEFINE, BULK_DEFINE, CLASS_DEFINERS, CODE_GLOBALS, DESC_DEFINES, FP_SOURCES, GOPD,
    HANDOUTS, INDEX_CALL, Kind, NAMED_CALLS, READS, REFLECT_NS, Roads, SLOT_READS, SPECIES_IDX,
    SYMBOL_WALKS, TAGGED_HANDOUTS, WELL_KNOWN, function_tag, own_data_key,
};
use crate::cmd_build_dispatch_judge_coerce_hooks::HookPremise;
use crate::cmd_build_dispatch_judge_ctor_reach::{GET_PAIR, fixed_keys, slot_loads, symbol};
use crate::cmd_build_dispatch_judge_ctor_uses::{CTOR_KEY, ctor_key_ids, literals, use_lists};
use crate::cmd_build_dispatch_judge_ctor_walk::{KEY_SINKS, Walk};
use crate::cmd_build_dispatch_judge_unit::{NS_STATIC_CELL, UnitReads, ns_static, unit_call};

/// The roads of the program the judgment links.
pub(crate) fn collect(module: &Module, live: &[bool], unit: &UnitReads) -> Roads {
    let mut roads = Roads::default();
    let ctor_ids = ctor_key_ids(module);
    let premise = HookPremise::default();
    let hooks_fixed = || !unit.hooks_open() && premise.holds(module, live, false);
    for f in live_funcs(module, live) {
        let walk = Walk {
            module,
            f,
            lits: literals(f),
            uses: use_lists(f),
            hooks_fixed: &hooks_fixed,
            benign_key: own_data_key,
        };
        fn_roads(&walk, &ctor_ids, &mut roads);
    }
    for p in unit.placed() {
        for c in &p.facts.calls {
            unit_call(&p.symbol, &c.callee, &c.args, &mut roads);
        }
        if p.facts.strings.iter().any(|s| s == CTOR_KEY) {
            roads.hit(Kind::Yes, format!("unit:{}:spelled", p.symbol));
            roads.breaks(|| format!("unit:{}:spelled", p.symbol));
        }
    }
    roads
}

fn fn_roads(w: &Walk, ctor_ids: &HashSet<StringId>, roads: &mut Roads) {
    let (module, f) = (w.module, w.f);
    let fname = f.name.as_str();
    if tail_method_slots(f)
        .iter()
        .any(|s| !matches!(s, Some(Operand::ConstI64(_))))
    {
        roads.hit(Kind::Unknown, format!("mid:{fname}"));
    }
    spelled(w, ctor_ids, roads);
    let fixed = fixed_keys(module, f);
    let pinned = |op: Option<&Operand>| match op {
        Some(Operand::Value(v)) => fixed.contains(v) || symbol(f, &Operand::Value(*v)),
        _ => true,
    };
    let lit = |op: Option<&Operand>| match op {
        Some(Operand::Value(v)) => w
            .lits
            .get(v)
            .map(|s| &module.strings[s.0 as usize].bytes[..]),
        _ => None,
    };
    let mut answers = HashSet::new();
    for b in &f.blocks {
        for inst in &b.insts {
            let InstKind::Call(fid, args) = &inst.kind else {
                continue;
            };
            let name = module.funcs[fid.0 as usize].name.as_str();
            let key = |why: &str| format!("key:{fname}:{why}");
            if HANDOUTS.contains(&name)
                || TAGGED_HANDOUTS
                    .iter()
                    .any(|(n, at)| *n == name && function_tag(args.get(*at)))
                || (name == "__torajs_global_ident_get"
                    && lit(args.first()).is_some_and(|k| CODE_GLOBALS.contains(&k)))
            {
                roads.hit(Kind::Yes, name.to_string());
                roads.breaks(|| name.to_string());
            }
            if FP_SOURCES
                .iter()
                .any(|(n, at)| *n == name && at.is_none_or(|i| function_tag(args.get(i))))
            {
                roads.hit(Kind::Fp, name.to_string());
            }
            if let Some(&(_, mid)) = MID_CARRIERS.iter().find(|(n, _)| *n == name)
                && !matches!(args.get(mid), Some(Operand::ConstI64(_)))
            {
                roads.hit(Kind::Unknown, format!("mid:{fname}:{name}"));
            }
            let runtime_key = if let Some(&(_, mid, at)) = NAMED_CALLS.iter().find(|c| c.0 == name)
            {
                matches!(args.get(mid), Some(Operand::ConstI64(0))) && !pinned(args.get(at))
            } else if name == INDEX_CALL.0 {
                !pinned(args.get(INDEX_CALL.1))
            } else if let Some(&(_, at)) = DESC_DEFINES.iter().find(|d| d.0 == name) {
                !pinned(args.get(at))
            } else if name == ATTR_DEFINE.0 {
                !pinned(args.get(ATTR_DEFINE.1))
            } else {
                name == BULK_DEFINE || name == REFLECT_NS
            };
            if runtime_key {
                roads.hit(Kind::RuntimeKey, key(name));
                roads.breaks(|| key(name));
            }
            if name == NS_STATIC_CELL {
                let id = match args.first() {
                    Some(Operand::ConstI64(id)) => Some(*id),
                    _ => None,
                };
                ns_static(fname, id, roads);
            }
            if (name == WELL_KNOWN
                && !matches!(args.first(), Some(Operand::ConstI64(i)) if *i != SPECIES_IDX)
                && inst.result.is_some_and(|v| !species_kept(w, v)))
                || SYMBOL_WALKS.contains(&name)
            {
                roads.hit(Kind::Yes, format!("species:{fname}"));
                roads.breaks(|| format!("species:{fname}"));
            }
            let Some(&(_, at)) = READS.iter().find(|r| r.0 == name) else {
                continue;
            };
            if pinned(args.get(at)) {
                continue;
            }
            roads.breaks(|| key(name));
            if name == GOPD || name == "__torajs_fnprops_get_own" {
                roads.hit(Kind::RuntimeKey, key(name));
            } else if name == GET_PAIR {
                match args.get(2).and_then(|s| slot_loads(module, f, &w.uses, s)) {
                    Some(loads) => answers.extend(loads),
                    None => roads.hit(Kind::RuntimeKey, key("a pair slot")),
                }
            } else {
                answers.extend(inst.result);
            }
        }
    }
    if let Err(why) = w.follow(answers) {
        roads.hit(Kind::RuntimeKey, format!("key:{fname}:{why}"));
    }
}

/// R2: each use of a `"constructor"` literal of `w.f`.
fn spelled(w: &Walk, ctor_ids: &HashSet<StringId>, roads: &mut Roads) {
    let fname = w.f.name.as_str();
    let keys: Vec<ValueId> = (w.lits.iter())
        .filter(|(_, s)| ctor_ids.contains(s))
        .map(|(v, _)| *v)
        .collect();
    let mut answers = HashSet::new();
    for k in keys {
        for &u in w.uses_of(k) {
            match key_use(w, k, u) {
                Ok(Some(read)) => {
                    roads.breaks(|| format!("spelled:{fname}"));
                    answers.extend(read);
                }
                Ok(None) => {}
                Err(why) => {
                    roads.hit(Kind::Yes, format!("spelled:{fname}:{why}"));
                    roads.breaks(|| format!("spelled:{fname}"));
                }
            }
        }
    }
    if let Err(why) = w.follow(answers) {
        roads.hit(Kind::Yes, format!("spelled:{fname}:{why}"));
    }
}

/// One use of the literal `k`: `Ok(Some(answers))` for a read keyed by
/// it, `Ok(None)` for a write's or `in`'s key or a drop, `Err` for any
/// other use (the attribute define among them).
fn key_use(
    w: &Walk,
    k: ValueId,
    (bi, ii): (usize, Option<usize>),
) -> Result<Option<Vec<ValueId>>, String> {
    let Some(ii) = ii else {
        return Err("a terminator".into());
    };
    let inst = &w.f.blocks[bi].insts[ii];
    let InstKind::Call(fid, args) = &inst.kind else {
        return Err(format!("{:?}", inst.kind).chars().take(24).collect());
    };
    let name = w.module.funcs[fid.0 as usize].name.as_str();
    let mut at = (args.iter().enumerate()).filter(|(_, a)| **a == Operand::Value(k));
    let only = match (at.next(), at.next()) {
        (Some((p, _)), None) => Some(p),
        _ => None,
    };
    if name != ATTR_DEFINE.0
        && KEY_SINKS
            .iter()
            .any(|(n, p)| *n == name && only == Some(*p))
    {
        return Ok(None);
    }
    let read = READS.iter().any(|(n, p)| *n == name && only == Some(*p));
    if !read || name == GOPD || (SLOT_READS.contains(&name) && name != GET_PAIR) {
        return Err(name.to_string());
    }
    if name == GET_PAIR {
        return (args.get(2))
            .and_then(|s| slot_loads(w.module, w.f, &w.uses, s))
            .map(Some)
            .ok_or_else(|| "a pair slot".to_string());
    }
    Ok(Some(inst.result.into_iter().collect()))
}

/// Whether every use of the species symbol `v` (and of its boxes) is a
/// class body's definition under it, a read's key, or a retain or a
/// release.
fn species_kept(w: &Walk, v: ValueId) -> bool {
    let mut seen = HashSet::from([v]);
    let mut work = vec![v];
    while let Some(t) = work.pop() {
        for &(bi, ii) in w.uses_of(t) {
            let Some(ii) = ii else {
                if !matches!(w.f.blocks[bi].term, Terminator::CondBr { .. }) {
                    return false;
                }
                continue;
            };
            let inst = &w.f.blocks[bi].insts[ii];
            let derived = match &inst.kind {
                InstKind::RcInc(_) | InstKind::RcIncAny(_) | InstKind::RcDecAny(_) => false,
                InstKind::BoxAny(..) => true,
                InstKind::Call(fid, args) => {
                    let name = w.module.funcs[fid.0 as usize].name.as_str();
                    let at: Vec<usize> = (0..args.len())
                        .filter(|&i| args[i] == Operand::Value(t))
                        .collect();
                    let keyed = |p: usize| at == [p];
                    if !(CLASS_DEFINERS.contains(&name) && keyed(1)
                        || READS.iter().any(|(n, p)| *n == name && keyed(*p)))
                    {
                        return false;
                    }
                    false
                }
                _ => return false,
            };
            if derived
                && let Some(r) = inst.result
                && seen.insert(r)
            {
                work.push(r);
            }
        }
    }
    true
}
