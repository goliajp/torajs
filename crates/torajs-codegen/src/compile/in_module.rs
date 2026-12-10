//! A function compiled as one of its module's: what its codegen reads
//! of the module around it, the throw register role the module gives
//! it (compile/throw_reg.rs), which reserves the ISA's throw register
//! out of its register pool and guards its frame, and its pin role
//! (compile/pin_reg.rs).

#[cfg(test)]
use core::convert::Infallible;

use torajs_core::ssa::id_hash::HashSet;
use torajs_core::ssa::{FuncId, Function, Module, Type};

use super::pin_reg::{PinPlan, PinRole};
use super::throw_reg::{Role, ThrowRegPlan};
use super::{
    AsmFunction as CompiledFunction, FnName, InlineSites, ModuleFunction, global_access, sibcall,
};
use crate::frame::FrameLayout;
use crate::isa::Isa;
use crate::regalloc::Assignment;

/// [`compile_function_at_with_loops`] without the loop ranges.
#[cfg(test)]
pub(crate) fn compile_function_at<I: Isa<Unsupported = Infallible>>(
    func: &Function,
    id: FuncId,
    facts: &ModuleFacts,
) -> CompiledFunction {
    let Ok((compiled, _)) = compile_function_at_with_loops::<I>(func, id, facts);
    compiled.map_name(|name| name.name)
}

/// [`compile_function_at`], with the byte ranges `[start, end)` of the
/// function's loops, shortest first, for the linker to keep each one
/// inside a 4 KiB region of the address space where it can (on
/// mini, Apple Silicon, one loop (objlit-optional-field-1m) ran 12-14%
/// slower straddling such a boundary, one (collatz) did not; the
/// readings are with the linker's `LOOP_REGION`).
pub(crate) fn compile_function_at_with_loops<I: Isa>(
    func: &Function,
    id: FuncId,
    facts: &ModuleFacts,
) -> Result<WithLoops, I::Unsupported> {
    let role = facts.throw_reg.role(id);
    let pin = facts.pin.role(id);
    // the throw register, then the pinned ones: at most two words and
    // two scalars
    let mut reserved = [I::THROW_REG; 5];
    let mut n = 1;
    for g in pin.reserved::<I>() {
        reserved[n] = g;
        n += 1;
    }
    let reserved = &reserved[usize::from(!role.reads)..n];
    let alloc =
        crate::linear_scan::allocate_linear_scan_reserving::<I>(func, facts.inline, reserved);
    let slots = (facts.in_slots(id), facts.pops(id));
    let (compiled, loops) = compile_with_role::<I>(func, alloc, facts, (role, pin, slots))?;
    Ok((compiled.map_name(|name| FnName { id, name }), loops))
}

/// What a function's codegen reads of the module around it.
#[derive(Debug, Clone, Default)]
pub struct ModuleFacts {
    /// Per-FuncId param types, declarations (extern intrinsics)
    /// included. [`call::emit_call`] reads `fn_sigs[callee]` to
    /// coerce each arg's actual SSA type to the declared param type
    /// — FCVTZS for f64→i64, SCVTF for i64→f64 at the call boundary.
    pub(crate) fn_sigs: ParamTypes,
    /// Per-FuncId return type of a function with a body (None for a
    /// declaration, and for a linked unit's function compiled in place
    /// of one, `Module::unit_code`); a sibling call reads it.
    pub(crate) fn_rets: Vec<Option<Type>>,
    /// Per-SigId return type of a fn-pointer signature; a sibling
    /// call through a pointer reads it.
    pub(crate) sig_rets: Vec<Type>,
    /// The runtime's `(tag, value)`-pair arithmetic (`-` `*` `/` `%`
    /// `**` on `any`), whose result a sibling call may prove to be an
    /// immediate (compile/sibcall.rs).
    pub(crate) arith_pair: Option<FuncId>,
    /// The intrinsic calls that open inline.
    pub(crate) inline: InlineSites,
    /// Symbols known to sit on an 8-byte boundary: the module's data
    /// globals of 8-byte slots and the runtime's 64-bit flags. An
    /// access through one may carry the page offset as its scaled
    /// immediate (compile/global_access.rs).
    pub(crate) aligned8_syms: HashSet<String>,
    /// Which functions hand a throw back in the ISA's throw register,
    /// and which read it.
    pub(crate) throw_reg: ThrowRegPlan,
    /// Which functions find a pinned field's words in the ISA's pin
    /// registers.
    pub(crate) pin: PinPlan,
    /// `TargetFacts::jscvt` of the module: `FpToInt32` is one
    /// `fjcvtzs`.
    pub(crate) jscvt: bool,
    /// Per `FuncId`, the incoming stack slots a sibling call of the
    /// function may overwrite (compile/sibcall_slots.rs); empty when
    /// none may.
    pub(crate) in_slots: Vec<u32>,
    /// Per `FuncId`, the stack slots a function that releases its own
    /// stack arguments takes, 0 for any other (compile/sibcall_pops.rs);
    /// empty when none does.
    pub(crate) pops: Vec<u32>,
}

impl ModuleFacts {
    pub fn of(module: &Module) -> ModuleFacts {
        let plans = (
            InlineSites::of_module(module),
            ThrowRegPlan::of(module),
            PinPlan::of(module),
        );
        ModuleFacts::with_plans(module, plans)
    }

    /// [`ModuleFacts::of`] with no intrinsic opening inline, no throw
    /// register role and no pin role, for a target whose emitters cover
    /// none of them yet: every call stays a call, and a throw goes back
    /// through the runtime's pending-throw slot alone.
    pub(crate) fn unplanned(module: &Module) -> ModuleFacts {
        ModuleFacts::with_plans(module, Default::default())
    }

    /// These facts with the incoming stack slots each function may
    /// overwrite under `I`'s argument registers.
    pub(crate) fn with_in_slots<I: Isa>(self, module: &Module) -> ModuleFacts {
        ModuleFacts {
            in_slots: super::sibcall_slots::of::<I>(module),
            ..self
        }
    }

    /// These facts with the functions that release their own stack
    /// arguments under `I`'s argument registers; such a function
    /// overwrites none of its incoming slots, which its callers no
    /// longer release.
    pub(crate) fn with_pops<I: Isa>(mut self, module: &Module) -> ModuleFacts {
        let pops = super::sibcall_pops::of::<I>(module, &self);
        for (slots, &n) in self.in_slots.iter_mut().zip(&pops) {
            if n > 0 {
                *slots = 0;
            }
        }
        ModuleFacts { pops, ..self }
    }

    fn in_slots(&self, f: FuncId) -> u32 {
        self.in_slots.get(f.0 as usize).copied().unwrap_or(0)
    }

    /// The stack slots `f` releases itself, 0 when its callers do.
    pub(crate) fn pops(&self, f: FuncId) -> u32 {
        self.pops.get(f.0 as usize).copied().unwrap_or(0)
    }

    /// The facts read off `module` itself, around the plans the caller
    /// built: a plan is built once, never built empty and then replaced.
    fn with_plans(
        module: &Module,
        (inline, throw_reg, pin): (InlineSites, ThrowRegPlan, PinPlan),
    ) -> ModuleFacts {
        ModuleFacts {
            fn_sigs: ParamTypes::of(module),
            fn_rets: (module.funcs.iter().enumerate())
                .map(|(i, f)| {
                    let unit = module.unit_code.contains(&FuncId(i as u32));
                    (!f.is_declaration() && !unit).then_some(f.ret)
                })
                .collect(),
            sig_rets: module.signatures.iter().map(|(_, ret)| *ret).collect(),
            arith_pair: (module.funcs.iter())
                .position(|f| f.name == sibcall::ARITH_PAIR)
                .map(|i| FuncId(i as u32)),
            inline,
            aligned8_syms: global_access::aligned8_syms(module),
            throw_reg,
            pin,
            jscvt: module.target.jscvt,
            in_slots: Vec::new(),
            pops: Vec::new(),
        }
    }
}

/// Every function's parameter types in one buffer, indexed by FuncId:
/// one allocation for the module rather than one per declaration.
#[derive(Debug, Clone, Default)]
pub(crate) struct ParamTypes {
    types: Vec<Type>,
    /// `ends[i]` is where function `i`'s types end in `types`
    ends: Vec<u32>,
}

impl ParamTypes {
    fn of(module: &Module) -> ParamTypes {
        let mut types = Vec::new();
        let ends = (module.funcs.iter())
            .map(|f| {
                types.extend(f.params.iter().map(|v| f.values[v.0 as usize].ty));
                types.len() as u32
            })
            .collect();
        ParamTypes { types, ends }
    }

    /// The parameter types of function `i`, `None` past the module's.
    pub(crate) fn get(&self, i: usize) -> Option<&[Type]> {
        let end = *self.ends.get(i)? as usize;
        let start = i.checked_sub(1).map_or(0, |p| self.ends[p] as usize);
        Some(&self.types[start..end])
    }
}

#[cfg(test)]
impl FromIterator<Vec<Type>> for ParamTypes {
    fn from_iter<T: IntoIterator<Item = Vec<Type>>>(iter: T) -> Self {
        let mut types = Vec::new();
        let ends = (iter.into_iter())
            .map(|ps| {
                types.extend(ps);
                types.len() as u32
            })
            .collect();
        ParamTypes { types, ends }
    }
}

/// A compiled function and the byte ranges `[start, end)` of its
/// loops, shortest first.
pub type WithLoops = (ModuleFunction, Vec<(u32, u32)>);

/// [`WithLoops`] before the function is named for its module.
pub(crate) type AsmWithLoops = (CompiledFunction, Vec<(u32, u32)>);

pub(crate) fn compile_with_role<I: Isa>(
    func: &Function,
    alloc: Assignment,
    facts: &ModuleFacts,
    (role, pin, (in_slots, pops)): (Role, PinRole, (u32, u32)),
) -> Result<AsmWithLoops, I::Unsupported> {
    // Frame carves alloca + spill + callee-save area in one sp
    // adjustment. `used_callee_*_mask` is 0 for leaf / non-crossing
    // functions, so this matches the pre-callee-save layout
    // byte-for-byte; call-crossing functions get the callee-save area
    // above the spill region (offsets unchanged — see `FrameLayout`).
    let guarded = role.guards.then_some(I::THROW_REG);
    let frame = FrameLayout {
        zeroed: guarded,
        in_slots,
        pops,
        fpr_save_bytes: I::FP_SAVE_BYTES,
        ..FrameLayout::with_callee_saved(
            alloc.total_frame_bytes(),
            alloc.used_callee_gpr_mask
                | guarded.map_or(0, |g| 1 << g.number())
                | pin.saved_mask::<I>(),
            alloc.used_callee_fpr_mask,
            alloc.has_calls,
        )
    };
    let (bytes, relocs, loops) = I::emit_function(func, &alloc, facts, &frame, (role, pin))?;
    let compiled = CompiledFunction {
        name: func.name.to_string(),
        bytes,
        relocs,
        frame,
        exported: false,
    };
    Ok((compiled, loops))
}
