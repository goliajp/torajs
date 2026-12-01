//! M2 Phase B Stage 4 — the fn-addr let-decl lane of
//! [`crate::ssa_lower_stmt_let_decl_global`], moved out under the
//! file-size line (body verbatim).

use crate::ast::face_slots::ConstFnInit;
use crate::ast::{Expr, ExprId};
use crate::ssa::{InstKind, Operand, Type};
use crate::ssa_lower::{LocalInfo, LowerCtx};

/// M2 Phase B Stage 4 — `let f = global_fn`: FnSig slot with FnAddr
/// store. Returns false when init is not a bare global-fn ident.
pub(crate) fn try_lower_fn_addr_let(ctx: &mut LowerCtx, name: &str, init: ExprId) -> bool {
    // A closure capturing this name will inc and drop the slot as a
    // capture box (`ssa_lower_closure::write_captures` — a `FnSig` is
    // Copy, so it takes that arm unconditionally), and a capture box
    // keeps its refcount at `slot - 8`. The slot below is a bare
    // alloca, so that word is the callee frame's saved `lr`: the
    // closure's env drop decremented a return address and the program
    // died of `EXC_ARM_DA_ALIGN` with `pc == lr == <return addr> - 1`.
    // Let the general path claim the declaration instead — it is the
    // one that knows to heap-promote an escape-captured binding, the
    // same reason `try_sub_siblings` yields on `forward_capture_boxes`.
    if ctx.escape_captured_lets.contains(name) {
        return false;
    }
    let Expr::Ident(src_name) = ctx.ast.get_expr(init) else {
        return false;
    };
    if ctx.locals.contains_key(src_name) {
        return false;
    }
    let Some(fid) = ctx.fn_table.get(src_name).copied() else {
        return false;
    };
    let Some(sig_id) = ctx.fn_sig_ids.get(&fid).copied() else {
        return false;
    };
    let ty = Type::FnSig(sig_id);
    let slot = ctx.binding_slot_alloca(ty, name);
    let v = (ctx.f).append_inst(ctx.cur_block, InstKind::FnAddr(fid), ty, None);
    ctx.scans.shell_notes.note_addr(src_name);
    ctx.f.append_void(
        ctx.cur_block,
        InstKind::Store(Operand::Value(v), Operand::Value(slot), 0),
    );
    let cur_depth = ctx.scope_stack.len() - 1;
    ctx.locals.insert(
        name.to_string(),
        LocalInfo {
            slot,
            ty,
            moved: false,
            borrowed: false,
            boxed: false,
            copy_box: false,
            scope_depth: cur_depth,
        },
    );
    let top = ctx.scope_stack.last_mut().expect("scope frame");
    top.push(name.to_string());
    true
}

/// What the lowering reads the identifier of a `const n = <ident>`
/// initializer as, in the order the identifier lowering resolves it
/// (`ssa_lower_ident::lower`): a local binding first, then the clone the
/// checker retargeted the read to, then a declared function. None when
/// it reads neither a local nor a declared function, as a generic
/// original that never lowers reads with no retarget.
enum AliasRead {
    Local,
    Function(String),
}

fn alias_read(ctx: &LowerCtx, src: &str, init: ExprId) -> Option<AliasRead> {
    if ctx.locals.contains_key(src) {
        return Some(AliasRead::Local);
    }
    if let Some(mono) = ctx.call_retargets.get(&init)
        && ctx.fn_table.contains_key(mono)
    {
        return Some(AliasRead::Function(mono.clone()));
    }
    ctx.fn_table
        .contains_key(src)
        .then(|| AliasRead::Function(src.to_string()))
}

/// The checker resolved `const name = src` where the binding is
/// declared (`FaceSlots::const_fn_inits`), and a call through `name`
/// may be retargeted to the clone of the function it named. Where the
/// lowering resolves `src` to a local or to a function, that has to be
/// the same thing: the declared function itself or its any-widened
/// clone when the checker read the declaration, a binding when it read
/// another alias of it. A disagreement would run another function than
/// the one the binding holds, so it stops the compile; a read the
/// lowering resolves to neither is not compared.
///
/// The ident lowering's module-foreign read and its global-object read
/// are not mirrored here; a read that one of those takes is judged as
/// the order above resolves it, so a disagreement there goes unseen.
pub(crate) fn assert_checker_read(ctx: &LowerCtx, name: &str, init: ExprId) {
    let Some(held) = ctx.ast.face_slots.const_fn_inits.get(&init) else {
        return;
    };
    let Expr::Ident(src) = ctx.ast.get_expr(init) else {
        return;
    };
    let read = alias_read(ctx, src, init);
    if let Err(msg) = judge_checker_read(name, src, held, read.as_ref()) {
        panic!("{msg}");
    }
}

/// The comparison of [`assert_checker_read`] on its own: Err carries the
/// message naming the binding, the function the checker resolved and
/// what the lowering reads `src` as; a read the lowering resolves to
/// neither a local nor a function is Ok.
fn judge_checker_read(
    name: &str,
    src: &str,
    held: &ConstFnInit,
    read: Option<&AliasRead>,
) -> Result<(), String> {
    let Some(read) = read else {
        return Ok(());
    };
    let clone = format!("{}$$anywv", held.decl);
    let agrees = match read {
        AliasRead::Local => !held.direct,
        AliasRead::Function(f) => held.direct && (*f == held.decl || *f == clone),
    };
    if agrees {
        return Ok(());
    }
    let here = match read {
        AliasRead::Local => "a local binding".to_string(),
        AliasRead::Function(f) => match f.strip_suffix("$$anywv") {
            Some(origin) => format!("the clone of the declared function `{origin}`"),
            None => format!("the declared function `{f}`"),
        },
    };
    let via = if held.direct {
        ""
    } else {
        " through another alias"
    };
    Err(format!(
        "ssa-lower: `const {name} = {src}` was resolved by the checker to the declared \
         function `{}`{via}, but `{src}` reads {here} here",
        held.decl,
    ))
}

#[cfg(test)]
mod tests {
    use super::{AliasRead, judge_checker_read};
    use crate::ast::face_slots::ConstFnInit;

    fn held(decl: &str, direct: bool) -> ConstFnInit {
        ConstFnInit {
            decl: decl.to_string(),
            direct,
        }
    }

    #[test]
    fn a_disagreement_names_the_binding_and_both_sides() {
        let msg = judge_checker_read("q", "op", &held("op", true), Some(&AliasRead::Local))
            .expect_err("a local read of a declaration read must stop");
        assert_eq!(
            msg,
            "ssa-lower: `const q = op` was resolved by the checker to the declared function \
             `op`, but `op` reads a local binding here"
        );
        let other = AliasRead::Function("opTop$$anywv".to_string());
        let msg = judge_checker_read("q", "op", &held("op", true), Some(&other))
            .expect_err("another function's clone must stop");
        assert!(msg.contains("`const q = op`"), "{msg}");
        assert!(msg.contains("declared function `op`"), "{msg}");
        assert!(
            msg.contains("the clone of the declared function `opTop`"),
            "{msg}"
        );
        let f = AliasRead::Function("op".to_string());
        let msg = judge_checker_read("r", "q", &held("op", false), Some(&f))
            .expect_err("a function read of an alias read must stop");
        assert!(msg.contains("`const r = q`"), "{msg}");
        assert!(msg.contains("`op` through another alias"), "{msg}");
        assert!(
            msg.contains("`q` reads the declared function `op` here"),
            "{msg}"
        );
    }

    #[test]
    fn an_agreement_does_not_stop() {
        let direct = held("op", true);
        for f in ["op", "op$$anywv"] {
            let read = AliasRead::Function(f.to_string());
            assert_eq!(judge_checker_read("q", "op", &direct, Some(&read)), Ok(()));
        }
        let alias = held("op", false);
        assert_eq!(
            judge_checker_read("r", "q", &alias, Some(&AliasRead::Local)),
            Ok(())
        );
    }

    #[test]
    fn an_unresolved_read_is_not_compared() {
        for direct in [true, false] {
            assert_eq!(
                judge_checker_read("q", "op", &held("op", direct), None),
                Ok(())
            );
        }
    }
}
