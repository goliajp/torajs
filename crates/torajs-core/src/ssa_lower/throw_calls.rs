//! The AST scan's may-throw prediction, and the entries that take a
//! call group and decide what follows the calls: a pending check, a
//! check that always stays, or none.

use std::collections::HashSet;

use std::panic::Location;

use crate::ssa::throw_ledger::{self, CheckKind};
use crate::ssa::{Ask, CallGroup, Called, Callee, FuncId, Operand, SigId, Type, ValueId};
use crate::ssa_lower::LowerCtx;

/// What the AST scan predicted, before any body is lowered. Lowering
/// reads it in two places only: `check_pending`, and the keyed reads.
pub(crate) struct Predicted {
    fns: HashSet<String>,
    props_run_code: bool,
    /// interim-shape-check: the functions, and whether the top level,
    /// the scan found handing an `any` value to a tested cell slot.
    interim: (HashSet<String>, bool),
}

impl Predicted {
    pub(crate) fn new(fns: HashSet<String>, props_run_code: bool) -> Self {
        Self {
            fns,
            props_run_code,
            interim: (HashSet::new(), false),
        }
    }

    /// [`Self::new`] with the scan's interim-shape-check answer.
    pub(crate) fn with_interim(self, interim: (HashSet<String>, bool)) -> Self {
        Self { interim, ..self }
    }

    /// interim-shape-check: whether the program holds a tested cell slot
    /// the scan found, so the test's kernel is declared.
    pub(crate) fn interim_declared(&self) -> bool {
        self.interim.1 || !self.interim.0.is_empty()
    }

    /// interim-shape-check: how a cell slot test in the function `name`
    /// (`top`: the function the top level lowers into) stands with the
    /// callers' throw checks: `checked` where the scan found the test,
    /// `checked-other` where the function raises for another reason (its
    /// callers check all the same), `unpredicted` where no caller checks
    /// and the test is not emitted.
    pub(crate) fn interim_gate(&self, name: &str, top: bool) -> &'static str {
        let (fns, top_found) = &self.interim;
        let found = if top { *top_found } else { fns.contains(name) };
        match (found, top || self.fns.contains(name)) {
            (true, _) => "checked",
            (false, true) => "checked-other",
            (false, false) => "unpredicted",
        }
    }

    /// A read by a non-integral key can run code: a getter, a proxy
    /// trap, a `toString`.
    pub(crate) fn keyed_reads_run_code(&self) -> bool {
        self.props_run_code
    }

    /// The prediction holds `name`.
    pub(crate) fn holds(&self, name: &str) -> bool {
        self.fns.contains(name)
    }

    /// Every name the prediction holds.
    pub(crate) fn names(&self) -> impl Iterator<Item = &String> {
        self.fns.iter()
    }
}

/// What the prediction is asked about the calls of the bodies named in
/// `names`, until the calls are settled.
pub(crate) fn ask_names<'n>(names: impl IntoIterator<Item = &'n String>) -> Vec<Ask> {
    names.into_iter().map(|n| Ask::Name(n.clone())).collect()
}

impl LowerCtx<'_> {
    /// [`crate::ssa::Function::call_user`] in the current block.
    pub(crate) fn call_user(
        &mut self,
        fid: FuncId,
        args: Vec<Operand>,
        ret: Option<Type>,
    ) -> Called {
        let b = self.cur_block;
        self.f.call_user(b, fid, args, ret)
    }

    /// [`Self::call_user`] answering in `ret_ty`: a void callee answers
    /// `ConstPtrNull`, the payload every Undefined-typed value carries.
    pub(crate) fn call_user_as(
        &mut self,
        fid: FuncId,
        args: Vec<Operand>,
        ret_ty: Type,
    ) -> (Operand, CallGroup) {
        if ret_ty == Type::Void {
            (Operand::ConstPtrNull, self.call_user(fid, args, None).group)
        } else {
            let (v, group) = self.call_user(fid, args, Some(ret_ty)).split();
            (Operand::Value(v), group)
        }
    }

    /// [`crate::ssa::Function::call_user_indirect`] in the current block.
    pub(crate) fn call_user_indirect(
        &mut self,
        callee: (SigId, Operand),
        args: Vec<Operand>,
        ret: Option<Type>,
        who: Callee,
    ) -> Called {
        let b = self.cur_block;
        self.f.call_user_indirect(b, callee, args, ret, who)
    }

    /// [`crate::ssa::Function::call_rt_indirect`] in the current block.
    pub(crate) fn call_rt_indirect(
        &mut self,
        callee: (SigId, Operand),
        args: Vec<Operand>,
        ret: Option<Type>,
    ) -> Option<ValueId> {
        let b = self.cur_block;
        self.f.call_rt_indirect(b, callee, args, ret)
    }

    /// The bodies of the module named in `names`, the list a slot call
    /// may reach. While the calls are settled, a list with a name no
    /// body has is not known: the call is checked always.
    pub(crate) fn slot_of(&self, names: &[String]) -> Callee {
        let fids = names.iter().filter_map(|n| self.fn_table.get(n).copied());
        if throw_ledger::settling() && fids.clone().count() < names.len() {
            for n in names.iter().filter(|n| self.fn_table.get(n).is_none()) {
                throw_ledger::note_slot_drop(n);
            }
            return Callee::Unknown;
        }
        Callee::Slot(fids.collect())
    }

    /// A throw check after `group`'s calls, kept or dropped once the
    /// calls are settled. `owned` is a value the throw path drops.
    #[track_caller]
    pub(crate) fn check_pending(&mut self, group: CallGroup, owned: Option<(Operand, Type)>) {
        let site = Location::caller();
        self.pending(group, false, site, |ctx| ctx.emit_throw_check_inner(owned));
    }

    /// [`Self::check_pending`] whose throw path the call site emits.
    #[track_caller]
    pub(crate) fn check_pending_with(&mut self, group: CallGroup, emit: impl FnOnce(&mut Self)) {
        self.pending(group, false, Location::caller(), emit);
    }

    /// A throw check after `group`'s calls that stays whatever the
    /// settling finds.
    #[track_caller]
    pub(crate) fn check_always(&mut self, group: CallGroup, owned: Option<(Operand, Type)>) {
        let site = Location::caller();
        self.always(group, site, |ctx| ctx.emit_throw_check_inner(owned));
    }

    /// [`Self::check_always`] whose throw path the call site emits.
    #[track_caller]
    pub(crate) fn check_always_with(&mut self, group: CallGroup, emit: impl FnOnce(&mut Self)) {
        self.always(group, Location::caller(), emit);
    }

    /// The check after a runtime kernel that called the lane's callback:
    /// asked about the callback when the lane knows it, always there
    /// when it does not.
    #[track_caller]
    pub(crate) fn check_kernel_for(&mut self, known: Option<FuncId>) {
        match known {
            Some(f) => {
                let group = CallGroup::through_kernel(f);
                let site = Location::caller();
                self.pending(group, true, site, |ctx| ctx.emit_throw_check_inner(None));
            }
            None => self.check_kernel(),
        }
    }

    fn pending(
        &mut self,
        group: CallGroup,
        via_kernel: bool,
        site: &'static Location<'static>,
        emit: impl FnOnce(&mut Self),
    ) {
        let (callees, asks) = group.take();
        // a slot list with a name no body has (settling only)
        let unresolved = callees.contains(&Callee::Unknown);
        let today = self.predicted(if unresolved { &[] } else { &callees }, &asks);
        if !throw_ledger::settling() {
            if today {
                emit(self);
            }
            return;
        }
        // a kernel's group: no callee to settle, the check stays as
        // today's
        if callees.is_empty() && !today {
            return;
        }
        let kind = CheckKind {
            always: callees.is_empty() || unresolved,
            today,
            via_kernel,
            unresolved,
        };
        self.record(callees, &asks, kind, site, emit);
    }

    fn always(
        &mut self,
        group: CallGroup,
        site: &'static Location<'static>,
        emit: impl FnOnce(&mut Self),
    ) {
        let (callees, asks) = group.take();
        if !throw_ledger::settling() {
            emit(self);
            return;
        }
        let kind = CheckKind {
            always: true,
            today: false,
            via_kernel: false,
            unresolved: false,
        };
        self.record(callees, &asks, kind, site, emit);
    }

    fn record(
        &mut self,
        callees: Vec<Callee>,
        asks: &[Ask],
        kind: CheckKind,
        site: &'static Location<'static>,
        emit: impl FnOnce(&mut Self),
    ) {
        let at = self.cur_block;
        let start = (
            at,
            self.f.blocks.len(),
            self.f.blocks[at.0 as usize].insts.len(),
        );
        emit(self);
        let asks = format!("{asks:?}");
        self.f.record_check(start, callees, asks, kind, site);
    }

    // the one read of the prediction for a call: until the calls are
    // settled from the lowered bodies, a pending check is emitted when
    // the prediction answers yes
    fn predicted(&self, callees: &[Callee], asks: &[Ask]) -> bool {
        debug_assert!(
            !callees.contains(&Callee::Unknown),
            "a call of an unknown callee is checked always"
        );
        let holds = |name: &str| self.may_throw_fns.fns.contains(name);
        let callee = |fid| !self.is_intrinsic(fid) && holds(&self.f_name_of(fid));
        asks.iter().any(|a| match a {
            Ask::Callee(fid) => callee(*fid),
            Ask::Name(n) => holds(n),
            Ask::Either {
                test,
                then,
                otherwise,
            } => callee(if holds(test) { *then } else { *otherwise }),
        })
    }
}
