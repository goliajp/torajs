//! The x86-64 relocation types of the System V x86-64 psABI ("System V
//! Application Binary Interface, AMD64 Architecture Processor
//! Supplement", §4.4 Relocation Types).
//!
//! In the calculations `S` is the symbol's value, `A` the addend, `P`
//! the place being relocated, `B` the load base, `G` the offset of the
//! symbol's GOT entry, `GOT` the GOT's address, `L` the symbol's PLT
//! entry and `Z` the symbol's size. Types 39 and 40 were
//! `R_X86_64_PC32_BND` and `R_X86_64_PLT32_BND`; the psABI has
//! withdrawn them and they have no constant here. The types end at 42:
//! the `R_X86_64_CODE_*` types a newer psABI adds for APX are not here.

use super::TlsModel;

/// No relocation.
pub const R_X86_64_NONE: u32 = 0;
/// `S + A`, 64-bit data.
pub const R_X86_64_64: u32 = 1;
/// `S + A - P`, 32-bit signed.
pub const R_X86_64_PC32: u32 = 2;
/// `G + A`, 32-bit.
pub const R_X86_64_GOT32: u32 = 3;
/// `L + A - P`, 32-bit signed.
pub const R_X86_64_PLT32: u32 = 4;
/// Dynamic: copy the symbol's data from a shared object at load time.
pub const R_X86_64_COPY: u32 = 5;
/// Dynamic: `S`, fills a GOT entry.
pub const R_X86_64_GLOB_DAT: u32 = 6;
/// Dynamic: `S`, fills a PLT's GOT entry.
pub const R_X86_64_JUMP_SLOT: u32 = 7;
/// Dynamic: `B + A`.
pub const R_X86_64_RELATIVE: u32 = 8;
/// `G + GOT + A - P`, 32-bit signed.
pub const R_X86_64_GOTPCREL: u32 = 9;
/// `S + A`, 32-bit zero-extended.
pub const R_X86_64_32: u32 = 10;
/// `S + A`, 32-bit sign-extended.
pub const R_X86_64_32S: u32 = 11;
/// `S + A`, 16-bit.
pub const R_X86_64_16: u32 = 12;
/// `S + A - P`, 16-bit.
pub const R_X86_64_PC16: u32 = 13;
/// `S + A`, 8-bit.
pub const R_X86_64_8: u32 = 14;
/// `S + A - P`, 8-bit.
pub const R_X86_64_PC8: u32 = 15;
/// Dynamic TLS: ID of the module holding the symbol.
pub const R_X86_64_DTPMOD64: u32 = 16;
/// Dynamic TLS: offset in the module's TLS block, 64-bit.
pub const R_X86_64_DTPOFF64: u32 = 17;
/// TLS: offset in the initial TLS block, 64-bit.
pub const R_X86_64_TPOFF64: u32 = 18;
/// General dynamic: PC-relative offset of the symbol's GOT pair.
pub const R_X86_64_TLSGD: u32 = 19;
/// Local dynamic: PC-relative offset of the module's GOT pair.
pub const R_X86_64_TLSLD: u32 = 20;
/// Local dynamic: offset in the module's TLS block, 32-bit.
pub const R_X86_64_DTPOFF32: u32 = 21;
/// Initial exec: PC-relative offset of the GOT entry holding the TP
/// offset.
pub const R_X86_64_GOTTPOFF: u32 = 22;
/// Local exec: offset in the initial TLS block, 32-bit.
pub const R_X86_64_TPOFF32: u32 = 23;
/// `S + A - P`, 64-bit.
pub const R_X86_64_PC64: u32 = 24;
/// `S + A - GOT`, 64-bit.
pub const R_X86_64_GOTOFF64: u32 = 25;
/// `GOT + A - P`, 32-bit signed.
pub const R_X86_64_GOTPC32: u32 = 26;
/// `G + A`, 64-bit.
pub const R_X86_64_GOT64: u32 = 27;
/// `G + GOT - P + A`, 64-bit.
pub const R_X86_64_GOTPCREL64: u32 = 28;
/// `GOT - P + A`, 64-bit.
pub const R_X86_64_GOTPC64: u32 = 29;
/// `G + A`, 64-bit; the symbol also needs a PLT entry.
pub const R_X86_64_GOTPLT64: u32 = 30;
/// `L - GOT + A`, 64-bit.
pub const R_X86_64_PLTOFF64: u32 = 31;
/// `Z + A`, 32-bit.
pub const R_X86_64_SIZE32: u32 = 32;
/// `Z + A`, 64-bit.
pub const R_X86_64_SIZE64: u32 = 33;
/// TLS descriptor: PC-relative offset of the descriptor's GOT entry.
pub const R_X86_64_GOTPC32_TLSDESC: u32 = 34;
/// TLS descriptor: marks the call through the descriptor.
pub const R_X86_64_TLSDESC_CALL: u32 = 35;
/// Dynamic TLS: the descriptor itself.
pub const R_X86_64_TLSDESC: u32 = 36;
/// Dynamic: the value the resolver at `B + A` returns.
pub const R_X86_64_IRELATIVE: u32 = 37;
/// Dynamic: `B + A`, 64-bit (ILP32).
pub const R_X86_64_RELATIVE64: u32 = 38;
/// `G + GOT + A - P`, 32-bit signed, relaxable, no REX prefix.
pub const R_X86_64_GOTPCRELX: u32 = 41;
/// `G + GOT + A - P`, 32-bit signed, relaxable, with a REX prefix.
pub const R_X86_64_REX_GOTPCRELX: u32 = 42;

/// The psABI name of the types this crate defines a constant for.
pub fn x86_64_reloc_name(r_type: u32) -> Option<&'static str> {
    Some(match r_type {
        R_X86_64_NONE => "R_X86_64_NONE",
        R_X86_64_64 => "R_X86_64_64",
        R_X86_64_PC32 => "R_X86_64_PC32",
        R_X86_64_GOT32 => "R_X86_64_GOT32",
        R_X86_64_PLT32 => "R_X86_64_PLT32",
        R_X86_64_COPY => "R_X86_64_COPY",
        R_X86_64_GLOB_DAT => "R_X86_64_GLOB_DAT",
        R_X86_64_JUMP_SLOT => "R_X86_64_JUMP_SLOT",
        R_X86_64_RELATIVE => "R_X86_64_RELATIVE",
        R_X86_64_GOTPCREL => "R_X86_64_GOTPCREL",
        R_X86_64_32 => "R_X86_64_32",
        R_X86_64_32S => "R_X86_64_32S",
        R_X86_64_16 => "R_X86_64_16",
        R_X86_64_PC16 => "R_X86_64_PC16",
        R_X86_64_8 => "R_X86_64_8",
        R_X86_64_PC8 => "R_X86_64_PC8",
        R_X86_64_DTPMOD64 => "R_X86_64_DTPMOD64",
        R_X86_64_DTPOFF64 => "R_X86_64_DTPOFF64",
        R_X86_64_TPOFF64 => "R_X86_64_TPOFF64",
        R_X86_64_TLSGD => "R_X86_64_TLSGD",
        R_X86_64_TLSLD => "R_X86_64_TLSLD",
        R_X86_64_DTPOFF32 => "R_X86_64_DTPOFF32",
        R_X86_64_GOTTPOFF => "R_X86_64_GOTTPOFF",
        R_X86_64_TPOFF32 => "R_X86_64_TPOFF32",
        R_X86_64_PC64 => "R_X86_64_PC64",
        R_X86_64_GOTOFF64 => "R_X86_64_GOTOFF64",
        R_X86_64_GOTPC32 => "R_X86_64_GOTPC32",
        R_X86_64_GOT64 => "R_X86_64_GOT64",
        R_X86_64_GOTPCREL64 => "R_X86_64_GOTPCREL64",
        R_X86_64_GOTPC64 => "R_X86_64_GOTPC64",
        R_X86_64_GOTPLT64 => "R_X86_64_GOTPLT64",
        R_X86_64_PLTOFF64 => "R_X86_64_PLTOFF64",
        R_X86_64_SIZE32 => "R_X86_64_SIZE32",
        R_X86_64_SIZE64 => "R_X86_64_SIZE64",
        R_X86_64_GOTPC32_TLSDESC => "R_X86_64_GOTPC32_TLSDESC",
        R_X86_64_TLSDESC_CALL => "R_X86_64_TLSDESC_CALL",
        R_X86_64_TLSDESC => "R_X86_64_TLSDESC",
        R_X86_64_IRELATIVE => "R_X86_64_IRELATIVE",
        R_X86_64_RELATIVE64 => "R_X86_64_RELATIVE64",
        R_X86_64_GOTPCRELX => "R_X86_64_GOTPCRELX",
        R_X86_64_REX_GOTPCRELX => "R_X86_64_REX_GOTPCRELX",
        _ => return None,
    })
}

/// The TLS model of x86-64 relocation type `r_type`; `None` for a type
/// that does not address thread-local storage.
///
/// The sequences are those of Drepper's "ELF Handling For Thread-Local
/// Storage" §4.3 and the psABI's TLSDESC supplement: `TLSGD` is general
/// dynamic; `TLSLD` with its `DTPOFF32` offsets is local dynamic;
/// `GOTTPOFF` is initial exec; `TPOFF32` is local exec;
/// `GOTPC32_TLSDESC` and `TLSDESC_CALL` are a descriptor. Like
/// [`crate::tls_model`], only static types are sorted: `DTPMOD64`,
/// `DTPOFF64`, `TPOFF64` and `TLSDESC`, which a dynamic linker
/// processes (and `DTPOFF64` also in debug information), give `None`.
///
/// ```
/// use torajs_elf::{R_X86_64_TLSGD, R_X86_64_TPOFF32, TlsModel, x86_64_tls_model};
///
/// assert_eq!(x86_64_tls_model(R_X86_64_TPOFF32), Some(TlsModel::LocalExec));
/// assert_eq!(x86_64_tls_model(R_X86_64_TLSGD), Some(TlsModel::GeneralDynamic));
/// ```
pub fn x86_64_tls_model(r_type: u32) -> Option<TlsModel> {
    Some(match r_type {
        R_X86_64_TLSGD => TlsModel::GeneralDynamic,
        R_X86_64_TLSLD | R_X86_64_DTPOFF32 => TlsModel::LocalDynamic,
        R_X86_64_GOTTPOFF => TlsModel::InitialExec,
        R_X86_64_TPOFF32 => TlsModel::LocalExec,
        R_X86_64_GOTPC32_TLSDESC | R_X86_64_TLSDESC_CALL => TlsModel::Descriptor,
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::reloc::Elf64Rela;

    // values as glibc 2.41 <elf.h> defines them
    const ELF_H: [(u32, u32, &str); 41] = [
        (R_X86_64_NONE, 0, "R_X86_64_NONE"),
        (R_X86_64_64, 1, "R_X86_64_64"),
        (R_X86_64_PC32, 2, "R_X86_64_PC32"),
        (R_X86_64_GOT32, 3, "R_X86_64_GOT32"),
        (R_X86_64_PLT32, 4, "R_X86_64_PLT32"),
        (R_X86_64_COPY, 5, "R_X86_64_COPY"),
        (R_X86_64_GLOB_DAT, 6, "R_X86_64_GLOB_DAT"),
        (R_X86_64_JUMP_SLOT, 7, "R_X86_64_JUMP_SLOT"),
        (R_X86_64_RELATIVE, 8, "R_X86_64_RELATIVE"),
        (R_X86_64_GOTPCREL, 9, "R_X86_64_GOTPCREL"),
        (R_X86_64_32, 10, "R_X86_64_32"),
        (R_X86_64_32S, 11, "R_X86_64_32S"),
        (R_X86_64_16, 12, "R_X86_64_16"),
        (R_X86_64_PC16, 13, "R_X86_64_PC16"),
        (R_X86_64_8, 14, "R_X86_64_8"),
        (R_X86_64_PC8, 15, "R_X86_64_PC8"),
        (R_X86_64_DTPMOD64, 16, "R_X86_64_DTPMOD64"),
        (R_X86_64_DTPOFF64, 17, "R_X86_64_DTPOFF64"),
        (R_X86_64_TPOFF64, 18, "R_X86_64_TPOFF64"),
        (R_X86_64_TLSGD, 19, "R_X86_64_TLSGD"),
        (R_X86_64_TLSLD, 20, "R_X86_64_TLSLD"),
        (R_X86_64_DTPOFF32, 21, "R_X86_64_DTPOFF32"),
        (R_X86_64_GOTTPOFF, 22, "R_X86_64_GOTTPOFF"),
        (R_X86_64_TPOFF32, 23, "R_X86_64_TPOFF32"),
        (R_X86_64_PC64, 24, "R_X86_64_PC64"),
        (R_X86_64_GOTOFF64, 25, "R_X86_64_GOTOFF64"),
        (R_X86_64_GOTPC32, 26, "R_X86_64_GOTPC32"),
        (R_X86_64_GOT64, 27, "R_X86_64_GOT64"),
        (R_X86_64_GOTPCREL64, 28, "R_X86_64_GOTPCREL64"),
        (R_X86_64_GOTPC64, 29, "R_X86_64_GOTPC64"),
        (R_X86_64_GOTPLT64, 30, "R_X86_64_GOTPLT64"),
        (R_X86_64_PLTOFF64, 31, "R_X86_64_PLTOFF64"),
        (R_X86_64_SIZE32, 32, "R_X86_64_SIZE32"),
        (R_X86_64_SIZE64, 33, "R_X86_64_SIZE64"),
        (R_X86_64_GOTPC32_TLSDESC, 34, "R_X86_64_GOTPC32_TLSDESC"),
        (R_X86_64_TLSDESC_CALL, 35, "R_X86_64_TLSDESC_CALL"),
        (R_X86_64_TLSDESC, 36, "R_X86_64_TLSDESC"),
        (R_X86_64_IRELATIVE, 37, "R_X86_64_IRELATIVE"),
        (R_X86_64_RELATIVE64, 38, "R_X86_64_RELATIVE64"),
        (R_X86_64_GOTPCRELX, 41, "R_X86_64_GOTPCRELX"),
        (R_X86_64_REX_GOTPCRELX, 42, "R_X86_64_REX_GOTPCRELX"),
    ];

    #[test]
    fn constants_match_elf_h() {
        for (constant, value, name) in ELF_H {
            assert_eq!(constant, value, "{name}");
            assert_eq!(x86_64_reloc_name(value), Some(name));
        }
    }

    #[test]
    fn names_cover_exactly_the_defined_types() {
        for t in 0..64 {
            let defined = ELF_H.iter().any(|&(_, v, _)| v == t);
            assert_eq!(x86_64_reloc_name(t).is_some(), defined, "{t}");
        }
        assert_eq!(x86_64_reloc_name(39), None);
        assert_eq!(x86_64_reloc_name(40), None);
    }

    #[test]
    fn tls_models_sort_the_static_tls_types_only() {
        let sorted = [
            (R_X86_64_TLSGD, TlsModel::GeneralDynamic),
            (R_X86_64_TLSLD, TlsModel::LocalDynamic),
            (R_X86_64_DTPOFF32, TlsModel::LocalDynamic),
            (R_X86_64_GOTTPOFF, TlsModel::InitialExec),
            (R_X86_64_TPOFF32, TlsModel::LocalExec),
            (R_X86_64_GOTPC32_TLSDESC, TlsModel::Descriptor),
            (R_X86_64_TLSDESC_CALL, TlsModel::Descriptor),
        ];
        for t in 0..64 {
            let want = sorted.iter().find(|&&(r, _)| r == t).map(|&(_, m)| m);
            assert_eq!(x86_64_tls_model(t), want, "{t}");
        }
    }

    #[test]
    fn a_rela_carries_an_x86_64_type() {
        let r = Elf64Rela::new(0x7, 3, R_X86_64_PLT32, -4);
        let back = Elf64Rela::parse(&r.to_bytes()).unwrap();
        assert_eq!(x86_64_reloc_name(back.r_type()), Some("R_X86_64_PLT32"));
        assert_eq!((back.sym(), back.addend), (3, -4));
    }
}
