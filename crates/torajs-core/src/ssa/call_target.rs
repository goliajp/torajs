//! Who a call instruction calls, and what kind of function that is.

use super::{FnName, FnTable, FuncId, Function, Module, Type};

mod entries;

pub(crate) use entries::Ask;
pub use entries::{CallGroup, Called, Callee};

/// What kind of function a module entry is. Only the place that makes
/// a runtime kernel, a runtime body or an open-slot declaration can say
/// so; every other function is the user's, the default.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct FnOrigin(Origin);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum Origin {
    /// a body the user wrote, a clone of one, or a compiler-made body
    /// that calls user code
    #[default]
    User,
    /// a runtime routine declared without a body
    Kernel,
    /// a compiler-made body that calls no user code
    RtBody,
    /// the declaration an open class slot's call names, bound to a
    /// body only where the program is linked
    VdDecl,
}

impl FnOrigin {
    pub(crate) const VD_DECL: FnOrigin = FnOrigin(Origin::VdDecl);

    pub fn is_user(self) -> bool {
        self.0 == Origin::User
    }

    pub fn is_kernel(self) -> bool {
        self.0 == Origin::Kernel
    }

    pub fn is_rt_body(self) -> bool {
        self.0 == Origin::RtBody
    }

    pub fn is_vd_decl(self) -> bool {
        self.0 == Origin::VdDecl
    }
}

/// A runtime routine declared without a body.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Kernel(FuncId);

impl Kernel {
    /// Declares a runtime routine: a function with parameters and no
    /// blocks, whose body the backend supplies.
    pub(crate) fn declare(
        module: &mut Module,
        fn_table: &mut FnTable,
        name: &'static str,
        param_tys: &[Type],
        ret_ty: Type,
    ) -> Kernel {
        // a build declares about a thousand of these, and nothing reads a
        // declaration's parameters by name: none is given one
        let mut f = Function::new(FnName::from_static(name), ret_ty);
        for &t in param_tys {
            f.add_unnamed_param(t);
        }
        let k = Kernel::push_declaration(module, f);
        fn_table.insert_kernel(name, k);
        k
    }

    /// Appends a bodyless runtime declaration without registering it in
    /// the lowering table. Callers retain the returned kernel or look it
    /// up in the module after lowering.
    pub fn declare_outside_table(module: &mut Module, f: Function) -> Kernel {
        Kernel::push_declaration(module, f)
    }

    fn push_declaration(module: &mut Module, mut f: Function) -> Kernel {
        debug_assert!(f.blocks.is_empty(), "a kernel is declared without a body");
        f.origin = FnOrigin(Origin::Kernel);
        let k = Kernel(FuncId(module.funcs.len() as u32));
        module.funcs.push(f);
        k
    }

    pub fn fid(self) -> FuncId {
        self.0
    }

    /// The function id, borrowed: the name table hands out references.
    pub(super) fn fid_ref(&self) -> &FuncId {
        &self.0
    }

    /// Follows the function to its new index when the module's
    /// functions are renumbered; it stays the same kernel.
    pub(super) fn renumber(&mut self, f: impl FnOnce(&mut FuncId)) {
        f(&mut self.0);
    }
}

impl Module {
    /// The kernel `fid` names, when it is one.
    pub fn kernel(&self, fid: FuncId) -> Option<Kernel> {
        let f = self.funcs.get(fid.0 as usize)?;
        f.origin.is_kernel().then_some(Kernel(fid))
    }

    /// The kernel declared under `name`, for the steps that run once
    /// lowering no longer holds the function table.
    pub fn kernel_named(&self, name: &str) -> Option<Kernel> {
        let i =
            (self.funcs.iter()).position(|f| f.origin.is_kernel() && f.name.as_str() == name)?;
        Some(Kernel(FuncId(i as u32)))
    }
}

/// A compiler-made function body that calls no user code: a release,
/// a trace, a baked matcher, a face check.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RtBody(FuncId);

impl RtBody {
    /// Adds `f` to the module as a runtime body.
    pub(crate) fn push(module: &mut Module, mut f: Function) -> RtBody {
        f.origin = FnOrigin(Origin::RtBody);
        let rt = RtBody(FuncId(module.funcs.len() as u32));
        module.funcs.push(f);
        rt
    }

    /// Makes `f` the body of `self`, reserved earlier by [`RtBody::push`].
    pub(crate) fn install(self, module: &mut Module, mut f: Function) {
        f.origin = FnOrigin(Origin::RtBody);
        module.funcs[self.0.0 as usize] = f;
    }

    /// Marks `f` as a runtime body that its maker installs itself and
    /// never calls directly.
    pub(crate) fn mark(f: &mut Function) {
        f.origin = FnOrigin(Origin::RtBody);
    }

    pub fn fid(self) -> FuncId {
        self.0
    }

    /// The function id, borrowed: the name table hands out references.
    pub(super) fn fid_ref(&self) -> &FuncId {
        &self.0
    }
}

/// Who a call instruction calls.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct CallTarget(FuncId);

impl From<Kernel> for CallTarget {
    fn from(k: Kernel) -> CallTarget {
        CallTarget(k.0)
    }
}

impl From<RtBody> for CallTarget {
    fn from(rt: RtBody) -> CallTarget {
        CallTarget(rt.0)
    }
}

impl CallTarget {
    /// A callee named after the calls are settled: egraph, codegen,
    /// hand-built modules and tests.
    pub fn post_settle(fid: FuncId) -> CallTarget {
        CallTarget(fid)
    }

    pub fn fid(&self) -> FuncId {
        self.0
    }

    /// Follows the callee to its new index when the module's functions
    /// are renumbered; it stays the same callee.
    pub(super) fn renumber(&mut self, f: impl FnOnce(&mut FuncId)) {
        f(&mut self.0);
    }
}

mod sealed {
    pub trait Sealed {}
    impl Sealed for super::Kernel {}
    impl Sealed for super::RtBody {}
    impl Sealed for super::CallTarget {}
}

/// What a direct call can name: a kernel, a runtime body, or a callee
/// already typed as one.
///
/// A bare function id says nothing about what kind of function it
/// names, so it is not accepted:
///
/// ```compile_fail,E0277
/// use torajs_core::ssa::{FuncId, InstKind};
/// let _ = InstKind::call(FuncId(0), vec![]);
/// ```
#[diagnostic::on_unimplemented(
    message = "`InstKind::call` takes a typed callee, not `{Self}`",
    label = "a `{Self}` does not say what kind of function it names",
    note = "a runtime kernel: pass the `Kernel` from the function table or the intrinsics",
    note = "a compiler-made runtime body: pass the `RtBody` that `RtBody::push` returned",
    note = "a user function during lowering: `Function::call_user`; after settling user calls and clones (egraph, codegen, tests): `CallTarget::post_settle(fid)`"
)]
pub trait IntoCallTarget: sealed::Sealed {
    fn into_call_target(self) -> CallTarget;
}

impl IntoCallTarget for Kernel {
    fn into_call_target(self) -> CallTarget {
        CallTarget(self.0)
    }
}

impl IntoCallTarget for RtBody {
    fn into_call_target(self) -> CallTarget {
        CallTarget(self.0)
    }
}

impl IntoCallTarget for CallTarget {
    fn into_call_target(self) -> CallTarget {
        self
    }
}

impl super::InstKind {
    /// A direct call of a kernel, a runtime body or an already typed
    /// callee.
    pub fn call(target: impl IntoCallTarget, args: Vec<super::Operand>) -> super::InstKind {
        super::InstKind::Call(target.into_call_target(), args)
    }
}

impl std::ops::Deref for CallTarget {
    type Target = FuncId;

    fn deref(&self) -> &FuncId {
        &self.0
    }
}

impl PartialEq<Kernel> for FuncId {
    fn eq(&self, other: &Kernel) -> bool {
        *self == other.0
    }
}

/// Whose function an indirect call enters.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct IndirectTag(Tag);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Tag {
    /// a user value: function value, any-call, vtable slot, interface face
    User,
    /// the runtime machinery's own: release, trace, resolver
    Rt,
    /// made after the calls are settled
    PostSettle,
}

impl IndirectTag {
    /// An indirect call made after the calls are settled: egraph,
    /// codegen, hand-built modules and tests.
    pub fn post_settle() -> IndirectTag {
        IndirectTag(Tag::PostSettle)
    }

    pub fn is_user(&self) -> bool {
        self.0 == Tag::User
    }

    pub fn is_rt(&self) -> bool {
        self.0 == Tag::Rt
    }
}
