//! What the dispatch judgment ([`crate::cmd_build_dispatch_judge`])
//! has seen so far, one call at a time: the program's calls, read off
//! its SSA, and the calls of the functions a precompiled unit placed
//! into the program, read off the unit's facts
//! (`torajs_unit_build::link_facts`), each answered the same way.

use torajs_core::ssa::Operand;

use crate::cmd_build_dispatch_judge_buffer_world::BufferWorld;
use crate::cmd_build_dispatch_judge_callee::{CalleeFacts, observe_mid};
use crate::cmd_build_dispatch_judge_code_entry::CodeEntry;
use crate::cmd_build_dispatch_judge_ns_static::judge_ns_static;
use crate::cmd_build_dispatch_judge_obj_world::COERCION_KEEP;
use crate::cmd_build_dispatch_judge_regexp_world::REGEXP_TAG;

#[derive(Default)]
pub(crate) struct Seen {
    pub(crate) observed: Vec<i64>,
    pub(crate) keep_bits: u16,
    pub(crate) fallback: bool,
    pub(crate) ns_world: bool,
    pub(crate) print_world: bool,
    pub(crate) printer_ref: bool,
    pub(crate) any_writer: bool,
    pub(crate) typed_arr_print: bool,
    pub(crate) symbol_gate: bool,
    pub(crate) regexp_world: bool,
    pub(crate) regexp_ctor: bool,
    pub(crate) regexp_typed: bool,
    pub(crate) buffer: BufferWorld,
    pub(crate) code_entry: CodeEntry,
    /// (`@@match` reached directly, some symbol minted)
    pub(crate) match_symbol: (bool, bool),
}

impl Seen {
    /// Fold in a call of `name` (`facts`) with `args` that `caller`
    /// makes; `synth_error_caller` when the caller is one of the
    /// prologue-synthesized native-error functions.
    pub(crate) fn call(
        &mut self,
        (caller, synth_error_caller): (&str, bool),
        name: &str,
        facts: &CalleeFacts,
        args: &[Operand],
        diag: bool,
    ) {
        // a coercion, or constructing a native error from user-visible
        // code: its message coercion can reach user objects.
        // (Synth-internal edges — the factory calling its own ctor —
        // don't count.)
        if !synth_error_caller && (facts.synth_error || facts.coercion) {
            if diag && self.keep_bits & COERCION_KEEP != COERCION_KEEP {
                eprintln!("[judge] coercion keep: {caller} calls {name}");
            }
            self.keep_bits |= COERCION_KEEP;
        }
        if let Some(pos) = facts.mid_slot {
            observe_mid(args.get(pos), &mut self.observed, &mut self.fallback);
        }
        if facts.ns_static_cell {
            let (keep, print, fallback) = (
                &mut self.keep_bits,
                &mut self.print_world,
                &mut self.fallback,
            );
            judge_ns_static(args, diag, keep, print, fallback);
        }
        self.symbol_gate |= facts.symbol_gate;
        self.regexp_ctor |= facts.ctor_handout.hands_out(args, |t| t == REGEXP_TAG);
        self.buffer.observe(facts, args);
        self.code_entry.observe(name, facts, args);
        (facts.match_symbol).observe(facts.ctor_handout, args, &mut self.match_symbol);
        self.regexp_world |= facts.opens_regexp_world;
        self.regexp_typed |= facts.mints_regexp;
        self.ns_world |= facts.ns_world;
        if facts.fallback {
            if diag {
                eprintln!("[judge] fallback trigger: {name}");
            }
            self.fallback = true;
        }
        let bits = facts.family_bits;
        if diag && self.keep_bits & bits != bits {
            eprintln!("[judge] prefix keep: {name} -> {bits:#b}");
        }
        self.keep_bits |= bits;
        self.print_world |= facts.print_world;
        self.any_writer |= facts.any_writer;
        self.typed_arr_print |= facts.typed_arr_print;
        // user code somehow calls an arm seam directly — not a shape
        // we emit today; refuse to stub it.
        self.printer_ref |= facts.arm_sym;
    }
}
