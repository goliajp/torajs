//! `Elf64_Rela` — one 24-byte relocation with an explicit addend — the
//! AArch64 relocation types (AAELF64 §5.7) and the x86-64 ones (System V
//! x86-64 psABI §4.4).
//!
//! ```text
//!   offset size name
//!     0     8  r_offset   byte offset in the section being relocated
//!     8     8  r_info     symbol index << 32 | type
//!    16     8  r_addend   signed
//! ```

use crate::error::{ParseError, need};
use crate::le::{put, u64_at};

mod x86_64;
pub use x86_64::*;

/// No relocation.
pub const R_AARCH64_NONE: u32 = 0;
/// `S + A`, 64-bit data.
pub const R_AARCH64_ABS64: u32 = 257;
/// `S + A`, 32-bit data, overflow checked.
pub const R_AARCH64_ABS32: u32 = 258;
/// `S + A - P`, 64-bit data.
pub const R_AARCH64_PREL64: u32 = 260;
/// `S + A - P`, 32-bit data.
pub const R_AARCH64_PREL32: u32 = 261;
/// `ADRP`: `Page(S + A) - Page(P)`.
pub const R_AARCH64_ADR_PREL_PG_HI21: u32 = 275;
/// `ADD`: bits 11:0 of `S + A`.
pub const R_AARCH64_ADD_ABS_LO12_NC: u32 = 277;
/// `LDST8`: bits 11:0 of `S + A`.
pub const R_AARCH64_LDST8_ABS_LO12_NC: u32 = 278;
/// `B.cond`: `S + A - P`, 19 bits.
pub const R_AARCH64_CONDBR19: u32 = 280;
/// `B`: `S + A - P`, 26 bits.
pub const R_AARCH64_JUMP26: u32 = 282;
/// `BL`: `S + A - P`, 26 bits.
pub const R_AARCH64_CALL26: u32 = 283;
/// `LDST16`: bits 11:1 of `S + A`.
pub const R_AARCH64_LDST16_ABS_LO12_NC: u32 = 284;
/// `LDST32`: bits 11:2 of `S + A`.
pub const R_AARCH64_LDST32_ABS_LO12_NC: u32 = 285;
/// `LDST64`: bits 11:3 of `S + A`.
pub const R_AARCH64_LDST64_ABS_LO12_NC: u32 = 286;
/// `LDST128`: bits 11:4 of `S + A`.
pub const R_AARCH64_LDST128_ABS_LO12_NC: u32 = 299;
/// `ADRP` of the symbol's GOT slot.
pub const R_AARCH64_ADR_GOT_PAGE: u32 = 311;
/// `LDR` of the symbol's GOT slot, bits 11:3.
pub const R_AARCH64_LD64_GOT_LO12_NC: u32 = 312;
/// General dynamic: `ADRP` of the symbol's GOT pair.
pub const R_AARCH64_TLSGD_ADR_PAGE21: u32 = 513;
/// General dynamic: `ADD` of the symbol's GOT pair.
pub const R_AARCH64_TLSGD_ADD_LO12_NC: u32 = 514;
/// Initial exec: `ADRP` of the GOT slot holding the TP offset.
pub const R_AARCH64_TLSIE_ADR_GOTTPREL_PAGE21: u32 = 541;
/// Initial exec: `LDR` of that GOT slot.
pub const R_AARCH64_TLSIE_LD64_GOTTPREL_LO12_NC: u32 = 542;
/// Local exec: `ADD`, bits 23:12 of the TP offset.
pub const R_AARCH64_TLSLE_ADD_TPREL_HI12: u32 = 549;
/// Local exec: `ADD`, bits 11:0 of the TP offset, overflow checked.
pub const R_AARCH64_TLSLE_ADD_TPREL_LO12: u32 = 550;
/// Local exec: `ADD`, bits 11:0 of the TP offset.
pub const R_AARCH64_TLSLE_ADD_TPREL_LO12_NC: u32 = 551;
/// TLS descriptor: `ADRP` of the descriptor.
pub const R_AARCH64_TLSDESC_ADR_PAGE21: u32 = 562;
/// TLS descriptor: `LDR` of the resolver.
pub const R_AARCH64_TLSDESC_LD64_LO12: u32 = 563;
/// TLS descriptor: `ADD` of the descriptor's address.
pub const R_AARCH64_TLSDESC_ADD_LO12: u32 = 564;
/// TLS descriptor: marks the `BLR` to the resolver.
pub const R_AARCH64_TLSDESC_CALL: u32 = 569;

/// The TLS access model a relocation type belongs to (AAELF64
/// §5.7.11 to §5.7.15; for x86-64 see [`x86_64_tls_model`]). The
/// ranges below are the AArch64 types.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TlsModel {
    /// `__tls_get_addr` through a GOT pair (512-516).
    GeneralDynamic,
    /// Module base through `__tls_get_addr`, then DTP offsets
    /// (517-538, 572-573).
    LocalDynamic,
    /// TP offset loaded from the GOT (539-543).
    InitialExec,
    /// TP offset known at link time (544-559, 570-571).
    LocalExec,
    /// TLS descriptor and its resolver call (560-569).
    Descriptor,
}

/// The TLS model of relocation type `r_type`; `None` for a type that
/// does not address thread-local storage.
///
/// Only the static relocation types (AAELF64 §5.7) are sorted. The
/// dynamic TLS relocations 1028-1031 (`R_AARCH64_TLS_DTPMOD`,
/// `R_AARCH64_TLS_DTPREL`, `R_AARCH64_TLS_TPREL`, `R_AARCH64_TLSDESC`),
/// which only a dynamic linker processes, are not recognized and give
/// `None`.
pub fn tls_model(r_type: u32) -> Option<TlsModel> {
    Some(match r_type {
        512..=516 => TlsModel::GeneralDynamic,
        517..=538 | 572..=573 => TlsModel::LocalDynamic,
        539..=543 => TlsModel::InitialExec,
        544..=559 | 570..=571 => TlsModel::LocalExec,
        560..=569 => TlsModel::Descriptor,
        _ => return None,
    })
}

/// The AAELF64 name of the types this crate defines a constant for.
pub fn aarch64_reloc_name(r_type: u32) -> Option<&'static str> {
    Some(match r_type {
        R_AARCH64_NONE => "R_AARCH64_NONE",
        R_AARCH64_ABS64 => "R_AARCH64_ABS64",
        R_AARCH64_ABS32 => "R_AARCH64_ABS32",
        R_AARCH64_PREL64 => "R_AARCH64_PREL64",
        R_AARCH64_PREL32 => "R_AARCH64_PREL32",
        R_AARCH64_ADR_PREL_PG_HI21 => "R_AARCH64_ADR_PREL_PG_HI21",
        R_AARCH64_ADD_ABS_LO12_NC => "R_AARCH64_ADD_ABS_LO12_NC",
        R_AARCH64_LDST8_ABS_LO12_NC => "R_AARCH64_LDST8_ABS_LO12_NC",
        R_AARCH64_CONDBR19 => "R_AARCH64_CONDBR19",
        R_AARCH64_JUMP26 => "R_AARCH64_JUMP26",
        R_AARCH64_CALL26 => "R_AARCH64_CALL26",
        R_AARCH64_LDST16_ABS_LO12_NC => "R_AARCH64_LDST16_ABS_LO12_NC",
        R_AARCH64_LDST32_ABS_LO12_NC => "R_AARCH64_LDST32_ABS_LO12_NC",
        R_AARCH64_LDST64_ABS_LO12_NC => "R_AARCH64_LDST64_ABS_LO12_NC",
        R_AARCH64_LDST128_ABS_LO12_NC => "R_AARCH64_LDST128_ABS_LO12_NC",
        R_AARCH64_ADR_GOT_PAGE => "R_AARCH64_ADR_GOT_PAGE",
        R_AARCH64_LD64_GOT_LO12_NC => "R_AARCH64_LD64_GOT_LO12_NC",
        R_AARCH64_TLSGD_ADR_PAGE21 => "R_AARCH64_TLSGD_ADR_PAGE21",
        R_AARCH64_TLSGD_ADD_LO12_NC => "R_AARCH64_TLSGD_ADD_LO12_NC",
        R_AARCH64_TLSIE_ADR_GOTTPREL_PAGE21 => "R_AARCH64_TLSIE_ADR_GOTTPREL_PAGE21",
        R_AARCH64_TLSIE_LD64_GOTTPREL_LO12_NC => "R_AARCH64_TLSIE_LD64_GOTTPREL_LO12_NC",
        R_AARCH64_TLSLE_ADD_TPREL_HI12 => "R_AARCH64_TLSLE_ADD_TPREL_HI12",
        R_AARCH64_TLSLE_ADD_TPREL_LO12 => "R_AARCH64_TLSLE_ADD_TPREL_LO12",
        R_AARCH64_TLSLE_ADD_TPREL_LO12_NC => "R_AARCH64_TLSLE_ADD_TPREL_LO12_NC",
        R_AARCH64_TLSDESC_ADR_PAGE21 => "R_AARCH64_TLSDESC_ADR_PAGE21",
        R_AARCH64_TLSDESC_LD64_LO12 => "R_AARCH64_TLSDESC_LD64_LO12",
        R_AARCH64_TLSDESC_ADD_LO12 => "R_AARCH64_TLSDESC_ADD_LO12",
        R_AARCH64_TLSDESC_CALL => "R_AARCH64_TLSDESC_CALL",
        _ => return None,
    })
}

/// `Elf64_Rela`, field for field.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Elf64Rela {
    /// `r_offset`.
    pub offset: u64,
    /// `r_info`.
    pub info: u64,
    /// `r_addend`.
    pub addend: i64,
}

impl Elf64Rela {
    /// On-disk size.
    pub const SIZE: usize = 24;

    /// A relocation of type `r_type` against symbol `sym`.
    pub fn new(offset: u64, sym: u32, r_type: u32, addend: i64) -> Self {
        Self {
            offset,
            info: (u64::from(sym) << 32) | u64::from(r_type),
            addend,
        }
    }

    /// Decode the entry at the start of `b`.
    pub fn parse(b: &[u8]) -> Result<Self, ParseError> {
        need(b, Self::SIZE)?;
        Ok(Self {
            offset: u64_at(b, 0),
            info: u64_at(b, 8),
            addend: u64_at(b, 16) as i64,
        })
    }

    /// Encode to the on-disk form.
    pub fn to_bytes(&self) -> [u8; Self::SIZE] {
        let mut o = [0u8; Self::SIZE];
        put(&mut o, 0, &self.offset.to_le_bytes());
        put(&mut o, 8, &self.info.to_le_bytes());
        put(&mut o, 16, &self.addend.to_le_bytes());
        o
    }

    /// `ELF64_R_SYM(r_info)`: the symbol table index.
    pub fn sym(&self) -> u32 {
        (self.info >> 32) as u32
    }

    /// `ELF64_R_TYPE(r_info)`.
    pub fn r_type(&self) -> u32 {
        self.info as u32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips_with_a_negative_addend() {
        let r = Elf64Rela::new(0x24, 0x1_0002, R_AARCH64_ADR_PREL_PG_HI21, -8);
        let back = Elf64Rela::parse(&r.to_bytes()).unwrap();
        assert_eq!(back, r);
        assert_eq!(back.sym(), 0x1_0002);
        assert_eq!(back.r_type(), R_AARCH64_ADR_PREL_PG_HI21);
        assert_eq!(back.addend, -8);
        assert_eq!(
            Elf64Rela::parse(&r.to_bytes()[..16]),
            Err(ParseError::Truncated { need: 24, got: 16 })
        );
    }

    #[test]
    fn tls_models_follow_the_aaelf64_ranges() {
        assert_eq!(
            tls_model(R_AARCH64_TLSLE_ADD_TPREL_HI12),
            Some(TlsModel::LocalExec)
        );
        assert_eq!(
            tls_model(R_AARCH64_TLSLE_ADD_TPREL_LO12_NC),
            Some(TlsModel::LocalExec)
        );
        assert_eq!(
            tls_model(R_AARCH64_TLSDESC_CALL),
            Some(TlsModel::Descriptor)
        );
        assert_eq!(
            tls_model(R_AARCH64_TLSDESC_ADR_PAGE21),
            Some(TlsModel::Descriptor)
        );
        assert_eq!(
            tls_model(R_AARCH64_TLSGD_ADR_PAGE21),
            Some(TlsModel::GeneralDynamic)
        );
        assert_eq!(
            tls_model(R_AARCH64_TLSIE_ADR_GOTTPREL_PAGE21),
            Some(TlsModel::InitialExec)
        );
        assert_eq!(tls_model(R_AARCH64_CALL26), None);
        assert_eq!(tls_model(R_AARCH64_ABS64), None);
        for dynamic in 1028..=1031 {
            assert_eq!(tls_model(dynamic), None);
        }
    }

    #[test]
    fn every_named_type_has_its_own_name() {
        for t in [
            R_AARCH64_CALL26,
            R_AARCH64_JUMP26,
            R_AARCH64_LDST128_ABS_LO12_NC,
            R_AARCH64_TLSDESC_CALL,
        ] {
            assert!(aarch64_reloc_name(t).unwrap().starts_with("R_AARCH64_"));
        }
        assert_eq!(aarch64_reloc_name(9999), None);
    }
}
