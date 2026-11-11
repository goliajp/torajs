//! The x64 function table of a COFF object: one `RUNTIME_FUNCTION`
//! per prologue range in `.pdata`, each pointing at its `UNWIND_INFO`
//! in `.xdata`, which holds each distinct one once (as Go's linker
//! does): most frames of a program push the same registers and carve
//! the same few sizes. No entry has an exception handler; the image
//! linker sorts `.pdata` by address.

use std::collections::HashMap;

use torajs_codegen::unwind::{Prologue, Step};
use torajs_pe::{UnwindCode, UnwindInfo, UnwindOp};

use crate::coff::write::object::Target;

/// One `RUNTIME_FUNCTION` before relocation: `begin..end` counted from
/// the symbol `func`, its unwind data at `xdata` in the table's
/// `.xdata`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Entry {
    pub(crate) func: Target,
    pub(crate) begin: u32,
    pub(crate) end: u32,
    pub(crate) xdata: u32,
}

/// The `.xdata` bytes and the `.pdata` entries of an object's
/// functions.
#[derive(Debug, Default)]
pub(crate) struct FunctionTable {
    pub(crate) xdata: Vec<u8>,
    pub(crate) entries: Vec<Entry>,
    at: HashMap<Vec<u8>, u32>,
}

impl FunctionTable {
    /// Entries for each prologue of the function `at` bytes past the
    /// symbol `func`.
    pub(crate) fn add(&mut self, func: &Target, at: u32, prologues: &[Prologue]) {
        for p in prologues {
            let info = unwind_info(p);
            let xdata = *self.at.entry(info).or_insert_with_key(|info| {
                let at = self.xdata.len() as u32;
                self.xdata.extend_from_slice(info);
                at
            });
            self.entries.push(Entry {
                func: func.clone(),
                begin: at + p.begin,
                end: at + p.end,
                xdata,
            });
        }
    }
}

/// The `UNWIND_INFO` of `p`, without a frame register: every offset is
/// from rsp as the prologue leaves it.
pub(crate) fn unwind_info(p: &Prologue) -> Vec<u8> {
    let at = |off: u32| u8::try_from(off).expect("a prologue within 255 bytes");
    let codes: Vec<UnwindCode> = (p.steps.iter())
        .map(|&(end, step)| UnwindCode {
            end: at(end),
            op: match step {
                Step::Push(r) => UnwindOp::PushNonvol(r),
                Step::Alloc(n) => UnwindOp::Alloc(n),
                Step::SaveVector(r, off) => UnwindOp::SaveXmm128(r, off),
            },
        })
        .collect();
    let info = UnwindInfo {
        size_of_prolog: at(p.len),
        frame_register: 0,
        frame_offset: 0,
        codes: &codes,
    };
    let mut out = vec![0; info.len().expect("a prologue the unwind codes describe")];
    info.write(&mut out).expect("the length just measured");
    out
}
