//! Compiler-emitted dispatch-family stubs (RFC 20260824-s2-5
//! Phase B blade 2b).
//!
//! Each stub is one `b __torajs_dispatch_stub_reject` (4 bytes + a
//! BRANCH26 reloc, argument registers pass through untouched) named
//! after a family's arm seam. Being a user-`.o` definition it wins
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

use torajs_codegen::CompiledFunction;
use torajs_codegen::frame::FrameLayout;
use torajs_codegen::reloc::{CallTarget, Reloc, RelocKind};
use torajs_core::ssa::{InstKind, Module, Operand};
use torajs_link::format::ObjectFormat;
use torajs_link::link_config::{Guard, GuardedStub};

/// C names of the fifteen family arm seams (see
/// `torajs-anyvalue/src/dispatch_seam.rs`); every name here is one,
/// spelled for the format with `ObjectFormat::SYMBOL_PREFIX` where a
/// stub defines or calls it.
const FAMILY_ARMS: [&str; 15] = [
    "__torajs_dispatch_str_arm",
    "__torajs_dispatch_arr_arm",
    "__torajs_dispatch_dynobj_arm",
    "__torajs_dispatch_struct_arm",
    "__torajs_dispatch_mapset_arm",
    "__torajs_dispatch_iter_arm",
    "__torajs_dispatch_buffer_arm",
    "__torajs_dispatch_date_arm",
    "__torajs_dispatch_promise_arm",
    "__torajs_dispatch_regexp_arm",
    "__torajs_dispatch_bigint_arm",
    "__torajs_dispatch_symbol_arm",
    "__torajs_dispatch_closure_arm",
    "__torajs_dispatch_weak_arm",
    "__torajs_dispatch_num_arm",
];

/// Per-family printer / inspect kernels (defined in their family's
/// provider crate, referenced by anyvalue's inspect dispatch as
/// undef relocs). Stubbing one shadows the provider definition the
/// same way an arm stub shadows the torajs-dispatch default — the
/// provider atom loses its in-edges and the family's print world
/// strips. Reaching a stub at runtime is impossible in a correctly
/// judged program: a family that is stubbed has no values of that
/// tag to print.
const FAMILY_PRINTERS: [&str; 20] = [
    "__torajs_regex_print_inline",
    "__torajs_map_print",
    "__torajs_set_print",
    "__torajs_map_print_at",
    "__torajs_set_print_at",
    "__torajs_promise_print",
    "__torajs_date_to_iso_string",
    "__torajs_arraybuffer_print",
    "__torajs_typedarray_print",
    "__torajs_dataview_print",
    "__torajs_bigint_print_inline",
    "__torajs_symbol_print_inline",
    "__torajs_fn_print_inline",
    "__torajs_anyv_struct_print_inline",
    "__torajs_anyv_struct_print_inline_at",
    "__torajs_struct_put_own_rows_at",
    "__torajs_arr_print_any",
    "__torajs_arr_print_any_at",
    "__torajs_obj_print_any",
    "__torajs_obj_print_any_at",
];

/// The ns-static MINT seam (`torajs-anyvalue`'s minting sites call
/// it; `torajs-dispatch` owns the default). Stubbed for programs
/// that provably never put a namespace / ctor / globalThis object
/// into the any world — the whole ns-static dispatch universe
/// (boxed entry + DISPATCH table + every static's kernel)
/// dead-strips. fam_id 15 (the free slot between the arm roster
/// and the printers).
const NS_STATIC_SEAM: &str = "__torajs_ns_static_cell";

/// True when `ssa_name` is one of the arm
/// seams — the judgment scan refuses to stub a family whose seam
/// the user `.o` somehow references directly.
pub(crate) fn is_arm_sym(ssa_name: &str) -> bool {
    FAMILY_ARMS.contains(&ssa_name)
}

/// True when `ssa_name` is one of the printer kernels — a direct
/// typed-lane reference (e.g. `console.log(d)` emitting
/// `__torajs_date_to_iso_string`) keeps the whole print world.
pub(crate) fn is_printer_sym(ssa_name: &str) -> bool {
    FAMILY_PRINTERS.contains(&ssa_name)
}

/// One loud-reject stub per selected family arm (bit i of
/// `arm_bits` = `FAMILY_ARMS[i]`, lockstep with
/// `torajs_rc::any_method_family`'s bit order) plus, when
/// `printers` is set, every per-family printer kernel — appended to
/// the user fn list. `0x14000000` is the bare `b` opcode; the link
/// pass patches its imm26 like any BRANCH26 site (the opcode bits
/// are preserved), so the stub tail-branches into
/// `__torajs_dispatch_stub_reject` with x0-x5 untouched.
pub(crate) fn append_dispatch_stubs<F: ObjectFormat>(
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
        .then_some((7, "__torajs_ctor_date_call"))
        .into_iter();
    let printer_syms = if printers { &FAMILY_PRINTERS[..] } else { &[] };
    let printers_tagged = printer_syms.iter().enumerate().map(|(i, n)| (16 + i, *n));
    for (fam_id, name) in arms
        .chain(ns_tagged)
        .chain(ctor_date)
        .chain(printers_tagged)
    {
        let (bytes, relocs) = if PTR_RETURNING.contains(&name) {
            reject_stub_body_ptr::<F>(fam_id as u32)
        } else {
            reject_stub_body::<F>(fam_id as u32)
        };
        funcs.push(CompiledFunction {
            name: [F::SYMBOL_PREFIX, name].concat(),
            bytes,
            relocs,
            frame: FrameLayout::leaf_no_spill(),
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
pub(crate) fn regexp_world_stubs<F: ObjectFormat>(
    protocol: bool,
    protocol_zero: bool,
    algorithms: bool,
    ctor: bool,
) -> Vec<GuardedStub> {
    [
        (protocol, "__torajs_regexp_protocol_call"),
        (algorithms && !protocol, "__torajs_regexp_protocol_run"),
        (ctor, "__torajs_ctor_regexp_build"),
    ]
    .into_iter()
    .filter(|(on, _)| *on)
    .map(|(_, sym)| {
        let (bytes, relocs) = if protocol_zero && sym == "__torajs_regexp_protocol_call" {
            zero_stub_body()
        } else {
            reject_stub_body::<F>(9)
        };
        GuardedStub {
            sym: [F::SYMBOL_PREFIX, sym].concat(),
            bytes,
            relocs,
            guard: Guard::Symbols(Vec::new()),
        }
    })
    .collect()
}

/// The absent-member settle seam (torajs-dispatch, fam 58) is entered
/// only for a struct cell whose header carries `FLAG_OBJ_ABSENT_FIELD`,
/// and the one writer of that bit is the store an object literal that
/// leaves a member out makes into its own header. A program none of
/// whose functions makes such a store gets the stub, and the settle
/// world (deletion records, the layout table walk) leaves with it.
pub(crate) fn append_absent_settle_stub<F: ObjectFormat>(
    funcs: &mut Vec<CompiledFunction>,
    module: &Module,
) {
    let bit = i32::from(torajs_rc::flags::FLAG_OBJ_ABSENT_FIELD) << 16;
    let mints = module.funcs.iter().flat_map(|f| &f.blocks).any(|b| {
        b.insts
            .iter()
            .any(|i| matches!(i.kind, InstKind::Store(Operand::ConstI32(v), _, 4) if v & bit != 0))
    });
    if !mints {
        let (bytes, relocs) = reject_stub_body::<F>(58);
        funcs.push(CompiledFunction {
            name: [F::SYMBOL_PREFIX, "__torajs_obj_absent_settle"].concat(),
            bytes,
            relocs,
            frame: FrameLayout::leaf_no_spill(),
            exported: true,
        });
    }
}

/// The loud-reject stub body: `movz x7, #fam_id` (the unused 8th
/// C-ABI arg slot, so the landing pad can NAME the stripped family
/// in its TypeError — x0-x5 pass through untouched) + a bare `b`
/// whose BRANCH26 reloc the link pass patches into
/// `__torajs_dispatch_stub_reject`. Shared with the link-judged
/// stubs (`cmd_build_elide`), whose fam ids start at 40.
pub(crate) fn reject_stub_body<F: ObjectFormat>(fam_id: u32) -> (Vec<u8>, Vec<Reloc>) {
    reject_stub_in(F::SYMBOL_PREFIX, fam_id, false)
}

/// [`reject_stub_body`] for an entry that answers a pointer: the pad
/// answers NULL instead of the `undefined` bits.
pub(crate) fn reject_stub_body_ptr<F: ObjectFormat>(fam_id: u32) -> (Vec<u8>, Vec<Reloc>) {
    reject_stub_in(F::SYMBOL_PREFIX, fam_id, true)
}

/// [`reject_stub_body`] (`ptr`: [`reject_stub_body_ptr`]) for the
/// format whose C symbols carry `p`.
pub(crate) fn reject_stub_in(p: &str, fam_id: u32, ptr: bool) -> (Vec<u8>, Vec<Reloc>) {
    let pad = if ptr {
        "__torajs_dispatch_stub_reject_ptr"
    } else {
        "__torajs_dispatch_stub_reject"
    };
    stub_body_to(p, fam_id, pad)
}

/// A stub that answers 0, the same 8 bytes as [`reject_stub_body`] and
/// packed like it.
fn zero_stub_body() -> (Vec<u8>, Vec<Reloc>) {
    (
        torajs_link::isa_arm64::ANSWER_ZERO_STUB.to_vec(),
        Vec::new(),
    )
}

/// The stubbed entries above that answer a pointer.
const PTR_RETURNING: [&str; 2] = [NS_STATIC_SEAM, "__torajs_date_to_iso_string"];

fn stub_body_to(p: &str, fam_id: u32, pad: &str) -> (Vec<u8>, Vec<Reloc>) {
    let movz: u32 = 0xD280_0000 | (fam_id << 5) | 7;
    let mut bytes = movz.to_le_bytes().to_vec();
    bytes.extend_from_slice(&[0x00, 0x00, 0x00, 0x14]);
    let relocs = vec![Reloc {
        byte_offset: 4,
        kind: RelocKind::CallSite {
            target: CallTarget::Extern([p, pad].concat()),
        },
    }];
    (bytes, relocs)
}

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
    use torajs_link::format::MachO;

    fn protocol_stub(protocol_zero: bool) -> GuardedStub {
        regexp_world_stubs::<MachO>(true, protocol_zero, false, false)
            .into_iter()
            .find(|s| s.sym == "___torajs_regexp_protocol_call")
            .unwrap()
    }

    /// The protocol seam answers 0 only when asked to: inside the
    /// RegExp world a stubbed seam keeps the loud reject.
    #[test]
    fn protocol_stub_answers_zero_only_outside_the_world() {
        let zero = protocol_stub(true);
        assert_eq!(zero.bytes, torajs_link::isa_arm64::ANSWER_ZERO_STUB);
        assert!(zero.relocs.is_empty());
        let loud = protocol_stub(false);
        assert_eq!(
            (loud.bytes, loud.relocs.len()),
            (reject_stub_body::<MachO>(9).0, 1)
        );
    }
}
