//! The `u32` code each enum is stored as. Every `from_code` refuses a
//! code no variant has.

use crate::model::{Format, Isa, MethodKind, RelocKind};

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

pub(crate) const EXPORT_FUNCTION: u32 = 0;
pub(crate) const EXPORT_CLASS: u32 = 1;
pub(crate) const EXPORT_DATA: u32 = 2;
pub(crate) const EXPORT_TYPE: u32 = 3;

pub(crate) const TARGET_FUNC: u32 = 0;
pub(crate) const TARGET_BOXED_ENTRY: u32 = 1;
pub(crate) const TARGET_STATIC_STR: u32 = 2;
pub(crate) const TARGET_DYN_STR: u32 = 3;
pub(crate) const TARGET_DATA: u32 = 4;
pub(crate) const TARGET_NAME: u32 = 5;
