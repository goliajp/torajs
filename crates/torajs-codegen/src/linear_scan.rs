//! Linear Scan register allocation (Poletto & Sarkar 1999) — phase
//! 2 + 3 of the LS pipeline.
//!
//! Phase 2 = active-set sweep:
//!
//!   1. Sort all interval starts ascending.
//!   2. Walk in that order; before each new interval,
//!      *expire* any active interval whose `end < current.start`
//!      (its register returns to the free pool).
//!   3. Allocate the new interval a register from the appropriate
//!      class's free pool.
//!
//! Phase 3 = spill at active (Poletto&Sarkar §4.1, "spill at
//! interval"): when the appropriate free pool is empty, pick the
//! interval with the *furthest end* among `{active ∪ {new}}` and
//! spill it. The other interval keeps the register. This is the
//! cheapest choice because the spilled interval has the most
//! remaining liveness — pushing it to a stack slot frees the
//! reg-pressure slot for the longest stretch of code.
//!
//! Spill slots sit immediately above the alloca region in the
//! prologue-carved frame; offsets are sp-relative (already include
//! `raw_alloca_bytes`) so emit-side code only needs the raw `off`
//! to issue `LDR/STR scratch, [SP, #off]`. The spill cursor only
//! grows — slots are never reused across intervals, keeping the
//! allocator pass dead simple and matching the SSA "every value is
//! a single address" mental model.
//!
//! ## Frame facts
//!
//! Alloca slot offsets, the `has_calls` flag and every call site's
//! slot index come from one walk (`linear_scan_calls::scan_frame`);
//! params take their argument lanes (`I::ARG` and `I::FP_ARG` counted
//! independently) from `linear_scan_lanes::param_lanes`.

use torajs_core::ssa::block_freq::ENTRY_FREQ;
use torajs_core::ssa::{Function, InstKind, Operand};

use crate::coalesce::build_copy_classes;
use crate::compile::InlineSites;
use crate::isa::Isa;
use crate::linear_scan_calls::{
    CallCosts, FrameScan, collect_call_saves, crosses_call, crosses_call_from_entry, scan_frame,
};
use crate::linear_scan_lanes::{param_entries, param_lanes, reserved_scratch, ret_lane_free};
use crate::linear_scan_sweep::Sweep;
use crate::live_ranges::LazyRanges;
use crate::liveness::compute_liveness;
use crate::reg::{Gpr, Reg};
use crate::regalloc::{Assignment, collect_ret_value_ids};
use crate::spill_weight::compute_spill_weights_with;
use crate::value_map::ValueMap;

/// Linear-Scan register allocator with call-crossing awareness and
/// stack spill (see module docs).
#[cfg(test)]
pub(crate) fn allocate_linear_scan<I: Isa>(func: &Function) -> Assignment {
    allocate_linear_scan_with::<I>(func, InlineSites::default())
}

/// The allocator for a function whose intrinsic calls
/// `compile` opens inline: those sites call only on their slow arm.
pub(crate) fn allocate_linear_scan_with<I: Isa>(
    func: &Function,
    inline: InlineSites,
) -> Assignment {
    allocate_linear_scan_reserving::<I>(func, inline, &[])
}

/// [`allocate_linear_scan_with`] that hands `reserved` to no value
/// (the throw register of a function that reads it, compile/throw_reg.rs;
/// the pinned registers of a cluster member, compile/pin_reg.rs). A
/// `Pinned` value lives in its register.
pub(crate) fn allocate_linear_scan_reserving<I: Isa>(
    func: &Function,
    inline: InlineSites,
    reserved: &[Gpr],
) -> Assignment {
    let (mut intervals, blocks) = compute_liveness(func);
    let ret_vids = collect_ret_value_ids(func);

    let FrameScan {
        alloca_offsets,
        next_alloca_offset,
        has_calls,
        call_sites,
        call_rarity,
    } = scan_frame(func, inline);
    let (param_arg_reg, stack_params) = param_lanes::<I>(func);

    let widened = crate::zext_load::widened_loads(func);
    let pinned = crate::compile::pin_reg::pinned_homes::<I>(func, reserved);
    let fixed = crate::compile::pin_reg::copy_fixed(&ret_vids, &pinned);
    let classes = build_copy_classes(func, &intervals, &blocks, &fixed, &call_sites, &widened);
    let (mut weights, units) = compute_spill_weights_with(func, inline, &alloca_offsets);
    classes.fold_into(&mut intervals, &mut weights);
    let ranges = LazyRanges::new(func, &blocks, &intervals, &classes);
    let call_costs = CallCosts::new(&call_sites, &call_rarity, &units);
    let mut sweep = Sweep::<I>::new(next_alloca_offset, weights, call_costs, &ranges, reserved);
    sweep.by_value = ValueMap::with_ids(func.values.len());
    sweep.unspillable = crate::vec_homes::vector_values(func, &classes);
    sweep.log = crate::linear_scan_dump::wanted(func);
    sweep.alloca_slots = alloca_offsets;
    // an inline append's result lands where its accumulator is, or moves
    for inst in func.blocks.iter().flat_map(|b| &b.insts) {
        if let (Some(r), InstKind::Call(_, args)) = (inst.result, &inst.kind)
            && let Some(Operand::Value(acc)) = args.first()
            && inline.appends_in_place(&inst.kind)
        {
            let (r, acc) = (classes.leader(r.0), classes.leader(acc.0));
            sweep.hints.insert(r, acc);
        }
    }

    // Sweep every interval (params + inst/alloca results) by start;
    // ties broken by ValueId to keep the sweep deterministic.
    let mut keyed: Vec<(u32, u32)> = intervals.iter().map(|(&v, it)| (it.start, v)).collect();
    keyed.sort_unstable();
    let mut order: Vec<u32> = keyed.into_iter().map(|(_, v)| v).collect();
    crate::compile::pin_reg::home_pinned(&pinned, &mut sweep.by_value, &mut order);

    for vid in order {
        let interval = intervals[&vid];
        sweep.expire(interval.start);

        let ty = func
            .values
            .get(vid as usize)
            .map(|vi| &vi.ty)
            .expect("ValueId out of bounds");
        let is_fp = ty.is_fpr_class();
        // Params def at function ENTRY — before inst slot 0 — so a
        // call at p == interval.start still clobbers their
        // caller-saved arg register. `crosses_call`'s `p == start`
        // exemption is only sound for the call's own result; for a
        // param it silently hands out a clobbered arg reg (post-
        // inline/slot-forward SSA exposed this: a param consumed
        // after a leading call read garbage from its arg register).
        let crossing = if param_arg_reg.contains_key(&vid) || stack_params.contains_key(&vid) {
            crosses_call_from_entry(interval, &call_sites)
        } else {
            crosses_call(interval, &call_sites)
        };

        // Stack params (9th+ of a register class) arrive in the
        // caller's outgoing area; the prologue tail copies each into
        // whatever home the sweep picks here (`stack_param_entry_loads`
        // below), so the body treats them like any other value.
        if stack_params.contains_key(&vid) {
            let dst = if crossing {
                sweep.alloc_crossing(vid, interval, is_fp)
            } else {
                sweep.alloc_noncrossing(vid, interval, is_fp)
            };
            sweep.by_value.insert(vid, dst);
            sweep.activate(vid, interval, dst);
            continue;
        }

        // Params first (they own a fixed ABI arg register on
        // entry, even when also the ret value — matching the prior
        // Pass-B-then-Pass-C ordering).
        if let Some(&arg_reg) = param_arg_reg.get(&vid) {
            if !crossing && !reserved_scratch::<I>(arg_reg) {
                // Stays in its arg register; a pool register must not
                // be handed out while the param is live.
                sweep.by_value.insert(vid, arg_reg);
                if sweep.claim(arg_reg) {
                    sweep.activate(vid, interval, arg_reg);
                }
                continue;
            }
            // Crosses a call or arrives in reserved scratch — the arg
            // register would be clobbered. Relocate to a callee-saved reg
            // (or spill); entry moves come from final `by_value` after the
            // sweep so a later `spill_at_active` eviction stays sound.
            let dst = sweep.alloc_crossing(vid, interval, is_fp);
            sweep.by_value.insert(vid, dst);
            sweep.activate(vid, interval, dst);
            continue;
        }

        // Ret values: when their interval doesn't cross a call, the
        // ISA's RET / FP_RET is the ABI sink — we park them there
        // directly and `emit_terminator::Ret` is a no-op move.
        //
        // When the interval DOES cross a call (e.g. `return n + "x" +
        // "y"`, where the outer `__torajs_str_concat`'s result lives
        // across a subsequent `__torajs_str_drop` call before reaching
        // the ret), the return register is caller-saved and the
        // intervening call clobbers it — silently destroying the ret
        // value. Allocate callee-saved instead; `emit_terminator::Ret`
        // materializes the value into the return register at the
        // actual ret point (the move is skipped when already there).
        if ret_vids.contains(&vid) {
            if crossing {
                let dst = if sweep.save_calls {
                    sweep.alloc_crossing_saved(vid, interval, is_fp)
                } else {
                    sweep.alloc_crossing(vid, interval, is_fp)
                };
                sweep.by_value.insert(vid, dst);
                sweep.activate(vid, interval, dst);
                continue;
            }
            let reg = if is_fp {
                Reg::Fpr(I::FP_RET)
            } else {
                Reg::Gpr(I::RET)
            };
            // That lane may belong to the first param too — see
            // `ret_lane_free` for why the sweep can't see the clash.
            if ret_lane_free::<I>(func, reg, interval, &intervals, &sweep.by_value) {
                sweep.by_value.insert(vid, reg);
                continue;
            }
        }

        // an alloca no read of which costs anything once spilled
        // (`spill_weight::folds_alloca`) takes no register at all
        if sweep.weights.get(&vid) == Some(&0)
            && let Some(&slot) = sweep.alloca_slots.get(&vid)
        {
            sweep.by_value.insert(vid, Reg::SpillGpr(slot));
            continue;
        }

        sweep.alloc_value(vid, interval, is_fp, crossing, &call_sites);
    }

    sweep.rehome_saved();
    classes.fan_out(&mut sweep.by_value);
    if sweep.log {
        crate::linear_scan_dump::dump(func, &intervals, &sweep, &call_sites);
    }
    let (call_saves, vec_call_saves) = collect_call_saves(&mut sweep, &intervals, &call_sites);

    let alloca_offsets = std::mem::take(&mut sweep.alloca_slots);
    let total_spill_bytes = sweep.next_spill_offset - next_alloca_offset;

    let (param_entry_moves, stack_param_entry_loads) =
        param_entries(func, &sweep.by_value, &param_arg_reg, &stack_params);

    let mut assignment = Assignment::from_homes(
        sweep.by_value.into_slots(),
        alloca_offsets,
        next_alloca_offset,
        total_spill_bytes,
        has_calls,
    );
    assignment.widened = widened;
    assignment.used_callee_gpr_mask = sweep.used_callee_gpr_mask;
    assignment.used_callee_fpr_mask = sweep.used_callee_fpr_mask;
    assignment.param_entry_moves = param_entry_moves;
    assignment.stack_param_entry_loads = stack_param_entry_loads;
    assignment.call_saves = call_saves;
    assignment.vec_call_saves = vec_call_saves;
    assignment.cold_blocks = cold_blocks(func, &units);
    crate::vec_homes::assert_vec_homes(func, &assignment);
    assignment
}

/// By block position, whether the block's estimated frequency (that of
/// its first slot in `units`) is at most a slow path's share of one
/// function entry.
fn cold_blocks(func: &Function, units: &[u64]) -> Vec<bool> {
    let slow = (ENTRY_FREQ as f64 * torajs_core::ssa::branch_prob::P_SLOW_PATH) as u64;
    let mut slot = 0usize;
    func.blocks
        .iter()
        .map(|b| {
            let cold = units.get(slot).is_some_and(|&f| f <= slow);
            slot += b.insts.len() + 1;
            cold
        })
        .collect()
}

#[cfg(test)]
mod tests;
