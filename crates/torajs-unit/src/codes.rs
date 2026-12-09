//! The `u32` code each enum is stored as. Every `from_code` refuses a
//! code no variant has.

use crate::model::{Format, Isa, MethodFlags, MethodKind};
use crate::model_reloc::RelocKind;

macro_rules! codes {
    ($ty:ty { $($variant:ident = $code:literal),* $(,)? }) => {
        impl $ty {
            pub(crate) fn code(self) -> u32 {
                match self {
                    $(<$ty>::$variant => $code,)*
                }
            }

            pub(crate) fn from_code(code: u32) -> Option<Self> {
                match code {
                    $($code => Some(<$ty>::$variant),)*
                    _ => None,
                }
            }
        }
    };
}

codes!(Isa {
    Aarch64 = 0,
    X86_64 = 1,
    Wasm32 = 2,
});

codes!(Format {
    MachO = 0,
    Elf64 = 1,
    Pe = 2,
    WasmComponent = 3,
});

codes!(MethodKind {
    Method = 0,
    Getter = 1,
    Setter = 2,
});

codes!(RelocKind {
    CallSite = 0,
    Page21 = 1,
    PageOff12 = 2,
    Pc32 = 3,
    AbsPtr64 = 4,
});

impl RelocKind {
    /// The bytes of code the relocation patches.
    pub(crate) fn width(self) -> usize {
        match self {
            RelocKind::AbsPtr64 => 8,
            _ => 4,
        }
    }
}

impl MethodFlags {
    pub(crate) fn code(self) -> u32 {
        u32::from(self.this_free)
            | (u32::from(self.twin_primary) << 1)
            | (u32::from(self.declared_here) << 2)
            | (u32::from(self.touches_private) << 3)
    }

    pub(crate) fn from_code(code: u32) -> Option<Self> {
        (code < 16).then_some(MethodFlags {
            this_free: code & 1 != 0,
            twin_primary: code & 2 != 0,
            declared_here: code & 4 != 0,
            touches_private: code & 8 != 0,
        })
    }
}

pub(crate) const EXPORT_FUNCTION: u32 = 0;
pub(crate) const EXPORT_CLASS: u32 = 1;
pub(crate) const EXPORT_DATA: u32 = 2;
pub(crate) const EXPORT_TYPE: u32 = 3;

pub(crate) const TARGET_FUNC: u32 = 0;
pub(crate) const TARGET_BOXED_ENTRY: u32 = 1;
pub(crate) const TARGET_STATIC_STR: u32 = 2;
pub(crate) const TARGET_DYN_STR: u32 = 3;
pub(crate) const TARGET_DATA: u32 = 4;
pub(crate) const TARGET_RUNTIME: u32 = 6;
pub(crate) const TARGET_PROGRAM_NAMED: u32 = 7;
pub(crate) const TARGET_PROGRAM_VTABLE: u32 = 8;
pub(crate) const TARGET_PROGRAM_VD_DECL: u32 = 9;
pub(crate) const TARGET_PROGRAM_LINKED_UNIT: u32 = 10;
