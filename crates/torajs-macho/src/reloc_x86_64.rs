//! The x86-64 relocation types of `<mach-o/x86_64/reloc.h>`. Every
//! pc-relative one patches a 4-byte field (`r_length = 2`) that the
//! processor reads relative to the end of the instruction; the field
//! holds the addend.

/// An absolute address, 8 bytes in a data section (`r_pcrel = 0`).
/// Also the minuend half of a [`X86_64_RELOC_SUBTRACTOR`] pair.
pub const X86_64_RELOC_UNSIGNED: u8 = 0;

/// A rip-relative operand whose field ends the instruction.
pub const X86_64_RELOC_SIGNED: u8 = 1;

/// A `call` or `jmp` rel32.
pub const X86_64_RELOC_BRANCH: u8 = 2;

/// A `movq _sym@GOTPCREL(%rip), %reg`: the load of a GOT slot, which a
/// linker may turn into a `leaq` of the symbol itself.
pub const X86_64_RELOC_GOT_LOAD: u8 = 3;

/// Any other instruction reading a GOT slot rip-relative: the slot has
/// to exist.
pub const X86_64_RELOC_GOT: u8 = 4;

/// The subtrahend half of a difference; the [`X86_64_RELOC_UNSIGNED`]
/// after it names the minuend.
pub const X86_64_RELOC_SUBTRACTOR: u8 = 5;

/// [`X86_64_RELOC_SIGNED`] with a 1-byte immediate after the field, so
/// the instruction ends 1 byte past it.
pub const X86_64_RELOC_SIGNED_1: u8 = 6;

/// [`X86_64_RELOC_SIGNED`] with a 2-byte immediate after the field.
pub const X86_64_RELOC_SIGNED_2: u8 = 7;

/// [`X86_64_RELOC_SIGNED`] with a 4-byte immediate after the field.
pub const X86_64_RELOC_SIGNED_4: u8 = 8;

/// A `movq _var@TLVP(%rip), %rdi`: the load of a thread-local
/// variable's descriptor pointer.
pub const X86_64_RELOC_TLV: u8 = 9;
