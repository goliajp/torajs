//! The calls of the user's side. These entries are the only code that
//! makes a call instruction aimed at a user function or a user value;
//! each such call hands back the group of calls a throw check answers
//! for, and one of the consuming entries has to take it.

use super::{CallTarget, IndirectTag, Tag};
use crate::ssa::{BlockId, FuncId, Function, InstKind, Operand, SigId, Type, ValueId};

/// Who a call of the user's side may reach.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Callee {
    /// one function of the module
    Fn(FuncId),
    /// an indirect call whose bodies are a known list: a vtable slot,
    /// an interface face
    Slot(Vec<FuncId>),
    /// an indirect call whose callee list is not known
    Unknown,
}

/// What the AST scan's prediction is asked about a group, until the
/// calls are settled from the lowered bodies.
#[derive(Debug)]
pub(crate) enum Ask {
    /// the callee, unless it is a runtime intrinsic
    Callee(FuncId),
    /// a name the prediction holds
    Name(String),
    /// `then` when the prediction holds `test`, `otherwise` when not
    Either {
        test: String,
        then: FuncId,
        otherwise: FuncId,
    },
}

/// The calls one throw check answers for. Neither `Copy` nor `Clone`:
/// a consuming entry takes it by value, and a debug build asserts that
/// one did.
#[derive(Debug)]
pub struct CallGroup {
    callees: Vec<Callee>,
    calls: u32,
    asks: Vec<Ask>,
    #[cfg(debug_assertions)]
    taken: bool,
}

/// A call of the user's side: its result, and the group a consuming
/// entry takes.
#[derive(Debug)]
pub struct Called {
    pub value: Option<ValueId>,
    pub group: CallGroup,
}

impl Called {
    /// The result of a call made with a result type, and its group.
    pub fn split(self) -> (ValueId, CallGroup) {
        let v = self.value.expect("the call was made with a result type");
        (v, self.group)
    }
}

impl CallGroup {
    fn of(callee: Callee, asks: Vec<Ask>) -> CallGroup {
        CallGroup {
            callees: vec![callee],
            calls: 1,
            asks,
            #[cfg(debug_assertions)]
            taken: false,
        }
    }

    /// The call of a runtime kernel some call sites make on the same
    /// path as a user call: no callee to settle, and until the calls
    /// are settled, the question today's check after it asks.
    pub(crate) fn of_kernel(k: super::Kernel) -> CallGroup {
        let mut g = CallGroup::of(Callee::Fn(k.fid()), vec![Ask::Callee(k.fid())]);
        g.callees.clear();
        g.calls = 0;
        g
    }

    /// The groups of two faces of one call, either of which may have
    /// consumed its own.
    pub fn join(a: Option<CallGroup>, b: Option<CallGroup>) -> Option<CallGroup> {
        match (a, b) {
            (Some(a), Some(b)) => Some(a.and(b)),
            (a, None) => a,
            (None, b) => b,
        }
    }

    /// The kernel call just made calls the user function `fid` on the
    /// lane's behalf: the group of that call.
    pub(crate) fn through_kernel(fid: FuncId) -> CallGroup {
        CallGroup::of(Callee::Fn(fid), vec![Ask::Callee(fid)])
    }

    /// Two groups one check answers for.
    pub fn and(mut self, mut other: CallGroup) -> CallGroup {
        self.callees.append(&mut other.callees);
        self.calls += std::mem::take(&mut other.calls);
        self.asks.append(&mut other.asks);
        other.take();
        self
    }

    /// Replaces what the prediction is asked about this group, for the
    /// call sites whose question today is not the callee's own name.
    pub(crate) fn asking(mut self, asks: Vec<Ask>) -> CallGroup {
        self.asks = asks;
        self
    }

    /// The callees and the questions, for a consuming entry; the group
    /// counts as taken.
    pub(crate) fn take(mut self) -> (Vec<Callee>, Vec<Ask>) {
        // one callee per call until a callee list covers several calls
        debug_assert_eq!(self.callees.len(), self.calls as usize);
        #[cfg(debug_assertions)]
        {
            self.taken = true;
        }
        (
            std::mem::take(&mut self.callees),
            std::mem::take(&mut self.asks),
        )
    }

    /// The calls hand whatever their callees leave pending back to the
    /// caller's own caller, unchecked.
    pub fn forwarded(self, f: &mut Function) {
        let (callees, _) = self.take();
        if let Some(l) = f.ledger_mut() {
            l.forward(callees);
        }
    }

    /// The call of `kernel` right after these calls takes what they
    /// leave pending.
    pub(crate) fn taken_by(self, f: &mut Function, _kernel: super::Kernel) {
        self.settled_by_other(f);
    }

    /// The callee is a suspendable function's resume body: a throw in it
    /// settles the result promise.
    pub(crate) fn settles_inside(self, f: &mut Function) {
        self.settled_by_other(f);
    }

    fn settled_by_other(self, f: &mut Function) {
        let (callees, _) = self.take();
        if let Some(l) = f.ledger_mut() {
            l.take(callees);
        }
    }
}

#[cfg(debug_assertions)]
impl Drop for CallGroup {
    fn drop(&mut self) {
        assert!(
            self.taken || std::thread::panicking(),
            "a call group of {} call(s) was dropped without a consuming entry",
            self.calls
        );
    }
}

impl Function {
    /// A direct call of the user function `fid`. `ret` is `None` for a
    /// call whose result is not kept.
    pub(crate) fn call_user(
        &mut self,
        block: BlockId,
        fid: FuncId,
        args: Vec<Operand>,
        ret: Option<Type>,
    ) -> Called {
        let kind = InstKind::Call(CallTarget(fid), args);
        let value = match ret {
            Some(ty) => Some(self.append_inst(block, kind, ty, None)),
            None => {
                self.append_void(block, kind);
                None
            }
        };
        let callee = Callee::Fn(fid);
        if let Some(l) = self.ledger_mut() {
            l.declare(&callee);
        }
        let group = CallGroup::of(callee, vec![Ask::Callee(fid)]);
        Called { value, group }
    }

    /// An indirect call of a user value through `ptr`.
    pub(crate) fn call_user_indirect(
        &mut self,
        block: BlockId,
        (sig, ptr): (SigId, Operand),
        args: Vec<Operand>,
        ret: Option<Type>,
        callee: Callee,
    ) -> Called {
        let kind = InstKind::CallIndirect(IndirectTag(Tag::User), sig, ptr, args);
        let value = match ret {
            Some(ty) => Some(self.append_inst(block, kind, ty, None)),
            None => {
                self.append_void(block, kind);
                None
            }
        };
        if let Some(l) = self.ledger_mut() {
            l.declare(&callee);
        }
        let group = CallGroup::of(callee, Vec::new());
        Called { value, group }
    }

    /// An indirect call of the runtime machinery's own function: a
    /// release, a trace, a tail-call resolver. No user code runs.
    pub(crate) fn call_rt_indirect(
        &mut self,
        block: BlockId,
        (sig, ptr): (SigId, Operand),
        args: Vec<Operand>,
        ret: Option<Type>,
    ) -> Option<ValueId> {
        let kind = InstKind::CallIndirect(IndirectTag(Tag::Rt), sig, ptr, args);
        if let Some(l) = self.ledger_mut() {
            l.declared_rt_indirect += 1;
        }
        match ret {
            Some(ty) => Some(self.append_inst(block, kind, ty, None)),
            None => {
                self.append_void(block, kind);
                None
            }
        }
    }

    /// Points the direct call at `at` in `block` at the user function
    /// `to`, keeping its arguments.
    pub(crate) fn retarget_call(&mut self, block: BlockId, at: usize, to: FuncId) {
        let from = match &mut self.blocks[block.0 as usize].insts[at].kind {
            InstKind::Call(target, _) => std::mem::replace(&mut target.0, to),
            other => panic!("retarget_call: not a direct call: {other:?}"),
        };
        if let Some(l) = self.throw_ledger.as_deref_mut() {
            l.retarget(from, to);
        }
    }
}
