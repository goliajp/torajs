//! Compiler-emitted dispatch-family stubs (RFC 20260824-s2-5
//! Phase B blade 2b).
//!
//! Each stub enters `__torajs_dispatch_stub_reject` with the argument
//! registers untouched ([`Glue::reject_stub`]) and is named after a
//! family's arm seam. Being a user-`.o` definition it wins
//! symbol resolution over the `torajs-dispatch` default arm
//! (`register_user_fn_syms` + the required-members walk are both
//! user-first), the default arm atom loses its in-edge, and the
//! family kernel dead-strips.
//!
//! Gate for this pre-blade: the `TORAJS_DISPATCH_STUB_ALL` env var
//! (pricing / diagnosis ONLY — it stubs every family uncondition-
//! ally, so any program that actually enters the any-method
//! dispatcher will throw the stub TypeError). The emitted-mid
//! judgment that turns this on automatically and soundly is blade
//! 2b proper; until then the default path appends nothing and the
//! artifact is byte-identical.

use torajs_codegen::frame::FrameLayout;
use torajs_core::ssa::{InstKind, Module, Operand};
use torajs_link::format::ObjectFormat;
use torajs_link::link_config::{Guard, GuardedStub, StubCode};
use torajs_link::symbol::lt::CompiledFunction;
use torajs_link::symbol::{StandIn, stand_in};
use torajs_unit_build::back::glue::Glue;
use torajs_unit_build::back::reject_stub::{reject_stub_body, reject_stub_body_ptr};

/// C names of the fifteen family arm seams (see
/// `torajs-anyvalue/src/dispatch_seam.rs`); every name here is one,
/// spelled for the format with `ObjectFormat::SYMBOL_PREFIX` where a
/// stub defines or calls it.
const FAMILY_ARMS: [StandIn; 15] = [
    StandIn::__torajs_dispatch_str_arm,
    StandIn::__torajs_dispatch_arr_arm,
    StandIn::__torajs_dispatch_dynobj_arm,
    StandIn::__torajs_dispatch_struct_arm,
    StandIn::__torajs_dispatch_mapset_arm,
    StandIn::__torajs_dispatch_iter_arm,
    StandIn::__torajs_dispatch_buffer_arm,
    StandIn::__torajs_dispatch_date_arm,
    StandIn::__torajs_dispatch_promise_arm,
    StandIn::__torajs_dispatch_regexp_arm,
    StandIn::__torajs_dispatch_bigint_arm,
    StandIn::__torajs_dispatch_symbol_arm,
    StandIn::__torajs_dispatch_closure_arm,
    StandIn::__torajs_dispatch_weak_arm,
    StandIn::__torajs_dispatch_num_arm,
];

/// Per-family printer / inspect kernels (defined in their family's
/// provider crate, referenced by anyvalue's inspect dispatch as
/// undef relocs). Stubbing one shadows the provider definition the
/// same way an arm stub shadows the torajs-dispatch default — the
/// provider atom loses its in-edges and the family's print world
/// strips. Reaching a stub at runtime is impossible in a correctly
/// judged program: a family that is stubbed has no values of that
/// tag to print.
const FAMILY_PRINTERS: [StandIn; 20] = [
    StandIn::__torajs_regex_print_inline,
    StandIn::__torajs_map_print,
    StandIn::__torajs_set_print,
    StandIn::__torajs_map_print_at,
    StandIn::__torajs_set_print_at,
    StandIn::__torajs_promise_print,
    StandIn::__torajs_date_to_iso_string,
    StandIn::__torajs_arraybuffer_print,
    StandIn::__torajs_typedarray_print,
    StandIn::__torajs_dataview_print,
    StandIn::__torajs_bigint_print_inline,
    StandIn::__torajs_symbol_print_inline,
    StandIn::__torajs_fn_print_inline,
    StandIn::__torajs_anyv_struct_print_inline,
    StandIn::__torajs_anyv_struct_print_inline_at,
    StandIn::__torajs_struct_put_own_rows_at,
    StandIn::__torajs_arr_print_any,
    StandIn::__torajs_arr_print_any_at,
    StandIn::__torajs_obj_print_any,
    StandIn::__torajs_obj_print_any_at,
];

/// The ns-static MINT seam (`torajs-anyvalue`'s minting sites call
/// it; `torajs-dispatch` owns the default). Stubbed for programs
/// that provably never put a namespace / ctor / globalThis object
/// into the any world — the whole ns-static dispatch universe
/// (boxed entry + DISPATCH table + every static's kernel)
/// dead-strips. fam_id 15 (the free slot between the arm roster
/// and the printers).
const NS_STATIC_SEAM: StandIn = StandIn::__torajs_ns_static_cell;

/// True when `ssa_name` is one of the arm
/// seams — the judgment scan refuses to stub a family whose seam
/// the user `.o` somehow references directly.
pub(crate) fn is_arm_sym(ssa_name: &str) -> bool {
    FAMILY_ARMS.iter().any(|entry| entry.c_name() == ssa_name)
}

/// True when `ssa_name` is one of the printer kernels — a direct
/// typed-lane reference (e.g. `console.log(d)` emitting
/// `__torajs_date_to_iso_string`) keeps the whole print world.
pub(crate) fn is_printer_sym(ssa_name: &str) -> bool {
    FAMILY_PRINTERS
        .iter()
        .any(|entry| entry.c_name() == ssa_name)
}

/// One loud-reject stub per selected family arm (bit i of
/// `arm_bits` = `FAMILY_ARMS[i]`, lockstep with
/// `torajs_rc::any_method_family`'s bit order) plus, when
/// `printers` is set, every per-family printer kernel — appended to
/// the user fn list. Each enters `__torajs_dispatch_stub_reject` with
/// the first six arguments untouched ([`Glue::reject_stub`]).
pub(crate) fn append_dispatch_stubs<F: ObjectFormat, I: Glue>(
    funcs: &mut Vec<CompiledFunction>,
    arm_bits: u16,
    ns_static: bool,
    printers: bool,
) {
    let arms = FAMILY_ARMS
        .into_iter()
        .enumerate()
        .filter(|(i, _)| arm_bits & (1 << i) != 0);
    let ns_tagged = ns_static.then_some((15, NS_STATIC_SEAM)).into_iter();
    // the ctor-call entry's Date arm strips with the date family
    // (bit 7): a Date ctor cell cannot be read off any receiver in
    // a program with no date values, so the arm shares the family's
    // judgment (and its landing-pad attribution).
    let ctor_date = (arm_bits & (1 << 7) != 0)
        .then_some((7, StandIn::__torajs_ctor_date_call))
        .into_iter();
    let printer_syms = if printers { &FAMILY_PRINTERS[..] } else { &[] };
    let printers_tagged = printer_syms.iter().enumerate().map(|(i, n)| (16 + i, *n));
    for (fam_id, name) in arms
        .chain(ns_tagged)
        .chain(ctor_date)
        .chain(printers_tagged)
    {
        let (bytes, relocs) = if PTR_RETURNING.contains(&name) {
            reject_stub_body_ptr::<F, I>(fam_id as u32)
        } else {
            reject_stub_body::<F, I>(fam_id as u32)
        };
        funcs.push(CompiledFunction {
            name: stand_in::<F>(name),
            bytes,
            relocs,
            frame: I::REJECT_FRAME,
            exported: true,
        });
    }
}

/// The three RegExp-world seams the judgment stubs
/// ([`crate::cmd_build_dispatch_judge_regexp_world`]): the protocol
/// seam, the protocol algorithms behind it and the ctor-value build
/// body, all rejecting under the
/// regexp family's name (bit 9) — they are that family's text, split
/// off by their own judgment. Offered to the link as guarded stubs
/// with no enabler, so a stub is applied exactly when some live atom
/// still imports its seam and costs nothing in a program that links
/// neither caller.
///
/// The algorithms seam's one importer is the protocol seam's default
/// body (torajs-regexp-lane): with that seam stubbed nothing imports
/// it, so it is offered only beside a live protocol seam.
///
/// With `protocol_zero` the protocol seam's stub answers 0 rather than
/// rejecting: the String.prototype.matchAll / replaceAll step 2 gate
/// asks it about every Object search value, and outside the RegExp
/// world no Object can answer IsRegExp yes
/// ([`crate::cmd_build_dispatch_judge_regexp_world`]), so 0, "carry
/// on", is the answer. Inside the world a stubbed seam keeps the loud
/// reject: there the judgment has proven no caller reaches it.
pub(crate) fn regexp_world_stubs<F: ObjectFormat, I: Glue>(
    protocol: bool,
    protocol_zero: bool,
    algorithms: bool,
    ctor: bool,
) -> Vec<GuardedStub> {
    [
        (protocol, StandIn::__torajs_regexp_protocol_call),
        (
            algorithms && !protocol,
            StandIn::__torajs_regexp_protocol_run,
        ),
        (ctor, StandIn::__torajs_ctor_regexp_build),
    ]
    .into_iter()
    .filter(|(on, _)| *on)
    .map(|(_, sym)| {
        let (bytes, relocs, frame) =
            if protocol_zero && sym == StandIn::__torajs_regexp_protocol_call {
                (
                    I::ANSWER_ZERO.to_vec(),
                    Vec::new(),
                    FrameLayout::leaf_no_spill(),
                )
            } else {
                let (bytes, relocs) = reject_stub_body::<F, I>(9);
                (bytes, relocs, I::REJECT_FRAME)
            };
        let code = StubCode {
            bytes,
            relocs,
            frame,
        };
        let sym = stand_in::<F>(sym);
        GuardedStub::new(sym, code, Guard::Symbols(Vec::new()))
    })
    .collect()
}

/// The absent-member settle seam (torajs-dispatch, fam 58) is entered
/// only for a struct cell whose header carries `FLAG_OBJ_ABSENT_FIELD`,
/// and the one writer of that bit is the store an object literal that
/// leaves a member out makes into its own header. A program none of
/// whose functions (a placed unit's in `unit` among them) makes such a
/// store gets the stub, and the settle world (deletion records, the
/// layout table walk) leaves with it.
const ABSENT_SETTLE: torajs_link::symbol::StandIn =
    torajs_link::symbol::StandIn::__torajs_obj_absent_settle;

pub(crate) fn append_absent_settle_stub<F: ObjectFormat, I: Glue>(
    funcs: &mut Vec<CompiledFunction>,
    module: &Module,
    unit: &[torajs_unit_build::back::units::PlacedFacts],
) {
    let bit = i32::from(torajs_rc::flags::FLAG_OBJ_ABSENT_FIELD) << 16;
    let mints = module.funcs.iter().flat_map(|f| &f.blocks).any(|b| {
        b.insts
            .iter()
            .any(|i| matches!(i.kind, InstKind::Store(Operand::ConstI32(v), _, 4) if v & bit != 0))
    }) || (unit.iter()).any(|p| p.facts.header_stores.iter().any(|v| v & bit != 0));
    if !mints {
        let (bytes, relocs) = reject_stub_body::<F, I>(58);
        funcs.push(CompiledFunction {
            name: torajs_link::symbol::stand_in::<F>(ABSENT_SETTLE),
            bytes,
            relocs,
            frame: I::REJECT_FRAME,
            exported: true,
        });
    }
}

/// The stubbed entries above that answer a pointer.
const PTR_RETURNING: [StandIn; 2] = [NS_STATIC_SEAM, StandIn::__torajs_date_to_iso_string];

/// Pricing/diagnosis override — forces every family stubbed
/// regardless of the judgment (see the module doc).
pub(crate) fn stub_all_enabled() -> bool {
    std::env::var_os("TORAJS_DISPATCH_STUB_ALL").is_some_and(|v| v != "0")
}

/// Diagnosis override — stubs the ns-static mint seam on top of the
/// judgment, to exercise its landing pad with every other family live.
pub(crate) fn stub_ns_forced() -> bool {
    std::env::var_os("TORAJS_DISPATCH_STUB_NS").is_some_and(|v| v != "0")
}

/// Kill switch — disables the blade-2b automatic judgment (emits no
/// stubs), for isolating a suspected wrong judgment in the field.
pub(crate) fn stub_off() -> bool {
    std::env::var_os("TORAJS_DISPATCH_STUB_OFF").is_some_and(|v| v != "0")
}

#[cfg(test)]
mod tests {
    use super::*;
    use torajs_codegen::isa::Arm64;
    use torajs_link::format::MachO;

    fn protocol_stub(protocol_zero: bool) -> GuardedStub {
        regexp_world_stubs::<MachO, Arm64>(true, protocol_zero, false, false)
            .into_iter()
            .find(|s| s.sym.spelled() == "___torajs_regexp_protocol_call")
            .unwrap()
    }

    /// The protocol seam answers 0 only when asked to: inside the
    /// RegExp world a stubbed seam keeps the loud reject.
    #[test]
    fn protocol_stub_answers_zero_only_outside_the_world() {
        let zero = protocol_stub(true);
        assert_eq!(zero.code.bytes, torajs_link::isa_arm64::ANSWER_ZERO_STUB);
        assert!(zero.code.relocs.is_empty());
        let loud = protocol_stub(false);
        assert_eq!(
            (loud.code.bytes.clone(), loud.code.relocs.len()),
            (reject_stub_body::<MachO, Arm64>(9).0, 1)
        );
    }
}
