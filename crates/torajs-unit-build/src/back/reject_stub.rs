//! The stubs that stand in for a judged-away runtime entry: each enters
//! a landing pad of the dispatch-stub family with the argument
//! registers untouched and names the family it stands for.

use torajs_link::format::ObjectFormat;
use torajs_link::symbol::{MachoName, c_symbol_static};

use super::glue::{Code, Glue};

/// The loud-reject stub body: it hands the landing pad `fam_id` as
/// its 8th C-ABI argument (unused by the seams, so the pad can NAME
/// the stripped family in its TypeError) with the first six passed
/// through untouched ([`Glue::reject_stub`]). Shared by the dispatch
/// stubs, the twin rows' reject and the link-judged stubs, whose fam
/// ids start at 40.
pub fn reject_stub_body<F: ObjectFormat, I: Glue>(fam_id: u32) -> Code {
    reject_stub_in::<F, I>(fam_id, false)
}

/// [`reject_stub_body`] for an entry that answers a pointer: the pad
/// answers NULL instead of the `undefined` bits.
pub fn reject_stub_body_ptr<F: ObjectFormat, I: Glue>(fam_id: u32) -> Code {
    reject_stub_in::<F, I>(fam_id, true)
}

/// [`reject_stub_body`] (`ptr`: [`reject_stub_body_ptr`]) for the
/// format whose C symbols carry `p`.
pub fn reject_stub_in<F: ObjectFormat, I: Glue>(fam_id: u32, ptr: bool) -> Code {
    let pad = if ptr {
        MachoName::literal("___torajs_dispatch_stub_reject_ptr")
    } else {
        MachoName::literal("___torajs_dispatch_stub_reject")
    };
    I::reject_stub(fam_id, &c_symbol_static::<F>(pad))
}

/// [`reject_stub_body`] landing on the trap pad, which stops on a trap
/// instruction: for a seam whose caller runs no throw check after it.
pub fn trap_stub_in<F: ObjectFormat, I: Glue>(fam_id: u32) -> Code {
    let pad = MachoName::literal("___torajs_dispatch_stub_reject_trap");
    I::reject_stub(fam_id, &c_symbol_static::<F>(pad))
}
