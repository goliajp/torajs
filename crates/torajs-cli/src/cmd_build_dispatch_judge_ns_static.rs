//! The dispatch judgment's reading of a reified namespace static
//! ([`crate::cmd_build_dispatch_judge::judge`]), moved out whole.

use torajs_core::ssa::Operand;

/// A reified namespace static: the constant id resolves the cell
/// kernel's modelled re-dispatch surface (per-static table).
pub(crate) fn judge_ns_static(
    args: &[Operand],
    diag: bool,
    keep_bits: &mut u16,
    print_world: &mut bool,
    fallback: &mut bool,
) {
    match args.first() {
        Some(Operand::ConstI64(id)) => match torajs_rc::ns_static_judge::ns_static_judge(*id) {
            torajs_rc::ns_static_judge::NsStaticJudge::Keep(bits) => {
                if diag && *keep_bits & bits != bits {
                    eprintln!("[judge] ns-static keep: id {id} -> {bits:#b}");
                }
                *keep_bits |= bits;
            }
            torajs_rc::ns_static_judge::NsStaticJudge::Print => {
                *print_world = true;
            }
            torajs_rc::ns_static_judge::NsStaticJudge::Fallback => {
                if diag {
                    eprintln!("[judge] ns-static fallback: id {id}");
                }
                *fallback = true;
            }
        },
        // a non-constant id slot: a lowering changed shape under us —
        // unknowable, punt.
        _ => *fallback = true,
    }
}
