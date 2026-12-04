//! Object cells through the allocator's thread cache, inline:
//! `Call(obj_alloc, [n])` and `Call(obj_drop_sized, [p, n])` with a
//! constant `n` that has a size class.

use torajs_abi::tlab::bucket_for;
use torajs_core::ssa::{FuncId, InstKind, Module, Operand};

/// `torajs_mmalloc::core::__torajs_core_tlab` by its Mach-O name: per
/// size class, a `{head, len}` stack of free blocks linked through
/// the blocks, which every sized allocation pops first and every
/// sized free pushes first.
pub(crate) const TLAB_SYM: &str = "___torajs_core_tlab";
pub(crate) const ALLOC_NAME: &str = "__torajs_obj_alloc";
pub(crate) const FREE_NAME: &str = "__torajs_obj_drop_sized";

/// The module's two object-cell intrinsics.
#[derive(Debug, Clone, Copy)]
pub struct CellOps {
    pub(crate) alloc: FuncId,
    pub(crate) free: FuncId,
}

impl CellOps {
    /// `None` leaves every cell call a plain call: in a census
    /// compiler, whose allocator counters the inline arms would
    /// bypass, in a use-after-free detector compiler, whose allocator
    /// keeps every freed block out of the rows, and under
    /// `TORAJS_CELL_INLINE_OFF=1` (bisect gate).
    pub fn of_module(module: &Module) -> Option<CellOps> {
        if cfg!(torajs_census)
            || cfg!(torajs_uaf_detect)
            || std::env::var_os("TORAJS_CELL_INLINE_OFF").is_some_and(|v| v == "1")
        {
            return None;
        }
        let find = |name: &str| {
            let at = module.funcs.iter().position(|f| f.name == name)?;
            Some(FuncId(at as u32))
        };
        Some(CellOps {
            alloc: find(ALLOC_NAME)?,
            free: find(FREE_NAME)?,
        })
    }

    /// The size class of the cell `kind` allocates or frees, when it
    /// is a call [`crate::isa::arm64::cell_emit::try_emit`] opens inline.
    pub(crate) fn inline_class(self, kind: &InstKind) -> Option<u32> {
        let InstKind::Call(fid, args) = kind else {
            return None;
        };
        let n = match args.as_slice() {
            [Operand::ConstI64(n)] if fid.fid() == self.alloc => *n,
            [Operand::Value(_), Operand::ConstI64(n)] if fid.fid() == self.free => *n,
            _ => return None,
        };
        let n = usize::try_from(n).ok().filter(|&n| n != 0)?;
        bucket_for(n).map(|c| c as u32)
    }
}
