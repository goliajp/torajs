//! One function's body as code: the blocks in layout order, each
//! opened, its instructions and its terminator emitted, and the
//! branches patched once every block's offset is known.

use torajs_core::ssa::{Function, id_hash::HashMap};

use super::cold_tail::ColdTail;
use super::entry::open_frame;
use super::terminator::{Fixups, emit_terminator};
use super::throw_reg::Role;
use super::{
    ModuleFacts, block_insts, fusions, landing, landing_emit, loop_ranges, pin_reg, sibcall,
    sibcall_emit, terminator, terminator_plan, throw_reg, throw_reg_emit, write_u32,
};
use crate::frame::FrameLayout;
use crate::isa::Arm64;
use crate::regalloc::Assignment;
use crate::reloc::AsmReloc as Reloc;

/// Code offset a non-fall-through block is padded to. Function
/// starts are 64-aligned by the linker, so this is absolute.
const BRANCH_TARGET_ALIGN: usize = 16;

/// The function's code, relocations and loop byte ranges; None when a
/// branch landed out of its reach (a bit test, or `far` left short).
/// With `far` left short, inline sites put their slow arms after the
/// last block ([`ColdTail`]).
pub(crate) fn emit_body(
    func: &Function,
    alloc: &Assignment,
    facts: &ModuleFacts,
    frame: &FrameLayout,
    (role, pin): (Role, pin_reg::PinRole),
    (bit_tests, far): (bool, bool),
) -> Option<loop_ranges::EmittedBody> {
    let mut bytes: Vec<u8> = Vec::new();
    let mut relocs: Vec<Reloc> = Vec::new();
    let mut fixups = Fixups::new(far);
    let mut tail = ColdTail::new(!far);

    // each block's start offset, for the branch-fixup pass's displacements
    let mut block_byte_starts: HashMap<u32, u32> =
        HashMap::with_capacity_and_hasher(func.blocks.len(), Default::default());

    let shrink = open_frame(&mut bytes, func, alloc, frame, pin);
    let in_slots = frame.in_slots;
    // a frameless return still releases the arguments the function does
    let frameless = FrameLayout {
        pops: frame.pops,
        ..FrameLayout::leaf_no_spill()
    };

    let fusions = fusions::Fusions::of(func, alloc, facts, role, bit_tests);

    // Where each branch lands, shared by the terminator emit (fall-
    // through elision needs the next block's final identity) and the
    // branch-fixup pass below.
    let landing = landing::Landing::of(func, alloc, &shrink);

    // A block no predecessor falls into starts on a 16-byte fetch
    // boundary, unless it is cold. The pad sits after an unconditional
    // branch or a return, so it never runs.
    let mut falls_in = true;
    // slot index of the block's first inst, numbered as in liveness
    let mut block_slot: u32 = 0;
    let emitted = landing.emitted(&func.blocks);
    let mut throws = throw_reg_emit::BlockHooks::of(func, facts, role, frame, &landing);
    for (bi, block) in func.blocks.iter().enumerate() {
        if !emitted[bi] {
            block_slot += block.insts.len() as u32 + 1;
            continue;
        }
        if !falls_in && !alloc.is_cold(bi) {
            while !bytes.len().is_multiple_of(BRANCH_TARGET_ALIGN) {
                write_u32(&mut bytes, crate::isa::arm64::enc::nop());
            }
        }
        let start = bytes.len();
        block_byte_starts.insert(block.id.0, start as u32);
        let (alloc, frame) =
            landing_emit::open_block(&mut bytes, block, &shrink, alloc, frame, &frameless);
        if throws.open(&mut bytes, &mut fixups, block, frame, start) {
            block_slot += block.insts.len() as u32 + 1;
            falls_in = false;
            continue;
        }
        let probe = fusions.reads_throw_reg(block.id.0);
        let fused = fusions.cmp_of(block.id.0).filter(|_| !probe);
        let planned = (facts, role, in_slots);
        let sib = sibcall::plan::<Arm64>(func, block, &landing.blocks_by_id, alloc, planned)
            .filter(|_| !pin.is_entry());
        let body = sib.as_ref().map_or(block.insts.len(), |s| s.at);
        let at = (block, body, block_slot);
        block_insts::emit_block_insts(
            &mut bytes,
            &mut relocs,
            func,
            at,
            alloc,
            facts,
            &fusions,
            &throws,
            &mut tail,
        );
        block_slot += block.insts.len() as u32 + 1;
        if let Some(s) = &sib {
            sibcall_emit::emit(&mut bytes, &mut relocs, s, alloc, facts, frame);
            falls_in = false;
            continue;
        }
        // The layout successor's final identity — a branch resolving
        // there is a fall-through and needs no B (the next emitted
        // block, or the empty-forwarder chain it heads, is about to
        // emit).
        let next = terminator_plan::Next {
            here: block.id,
            resolved: (bi + 1..func.blocks.len())
                .find(|&k| emitted[k])
                .map(|k| landing.resolve(func.blocks[k].id)),
        };
        assert!(!landing.is_hollow(block.id) || bytes.len() == start);
        emit_terminator(
            &mut bytes,
            &mut fixups,
            &block.term,
            frame,
            alloc,
            fused,
            &landing,
            next,
            terminator::ThrowExit {
                probe,
                signal: role.signals && throw_reg::has_signal(block),
            },
        );
        falls_in = terminator_plan::falls_through(&block.term, &landing, next);
    }

    if !terminator::patch_all(&mut bytes, &fixups, &landing, &block_byte_starts) {
        return None;
    }
    let (mut bytes, mut relocs, loops) =
        loop_ranges::emitted(func, bytes, relocs, &block_byte_starts);
    tail.place(&mut bytes, &mut relocs)
        .then_some((bytes, relocs, loops))
}
