//! The encoded-instruction value and the byte writer that builds it.

/// One encoded instruction.
///
/// x86-64 instructions are at most 15 bytes long (Intel SDM Vol. 2A,
/// §2.3.11), so the bytes live inline and an `Insn` is a plain value:
/// append [`as_bytes`](Insn::as_bytes) to the code buffer.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Insn {
    bytes: [u8; 15],
    len: u8,
    rel32_at: Option<u8>,
}

impl Insn {
    /// The encoded bytes.
    pub const fn as_bytes(&self) -> &[u8] {
        self.bytes.split_at(self.len as usize).0
    }

    /// The encoded length in bytes, `1..=15`.
    pub const fn len(&self) -> usize {
        self.len as usize
    }

    /// Always `false`: every instruction has at least one byte.
    pub const fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// The offset within the instruction of its 32-bit rip-relative
    /// field, or `None` when it has none.
    ///
    /// The field already holds `disp - (len - at)`: the displacement the
    /// operand asked for minus the bytes from the field's start to the
    /// end of the instruction. That is the addend `A` of an
    /// `R_X86_64_PC32` relocation whose place `P` is the field: the
    /// processor adds the field to the address of the *next*
    /// instruction, so `S + A - P` makes the operand address `S` plus
    /// the requested displacement.
    pub const fn rel32_at(&self) -> Option<u8> {
        self.rel32_at
    }

    /// The value pre-filled into the rip-relative field (see
    /// [`rel32_at`](Insn::rel32_at)), to record as a relocation's
    /// addend; `None` when there is no such field.
    pub const fn rel32_addend(&self) -> Option<i32> {
        match self.rel32_at {
            Some(at) => {
                let at = at as usize;
                Some(i32::from_le_bytes([
                    self.bytes[at],
                    self.bytes[at + 1],
                    self.bytes[at + 2],
                    self.bytes[at + 3],
                ]))
            }
            None => None,
        }
    }
}

/// Resolves a rel32 field at `code[at..at + 4]` against `target`, an
/// offset in the same buffer, the way a static linker resolves
/// `R_X86_64_PC32`: the field becomes `target + A - at`, where `A` is
/// the addend already in the field.
///
/// For an [`Insn`] appended at offset `start`, pass
/// `at = start + rel32_at`; the pre-filled addend then makes the
/// instruction address `target` (plus any displacement its operand
/// asked for).
///
/// # Panics
///
/// Panics if `code[at..at + 4]` is out of bounds.
pub fn patch_rel32(code: &mut [u8], at: usize, target: usize) {
    let field = &mut code[at..at + 4];
    let addend = i32::from_le_bytes([field[0], field[1], field[2], field[3]]);
    let value = target as i64 - at as i64 + i64::from(addend);
    debug_assert!(value == value as i32 as i64, "rel32 out of range");
    field.copy_from_slice(&(value as i32).to_le_bytes());
}

/// Appends an instruction's parts in encoding order: legacy prefix,
/// REX, opcode, ModRM, SIB, displacement, immediate.
pub(crate) struct Builder {
    bytes: [u8; 15],
    len: u8,
    rel32_at: Option<u8>,
}

impl Builder {
    pub(crate) const fn new() -> Builder {
        Builder {
            bytes: [0; 15],
            len: 0,
            rel32_at: None,
        }
    }

    pub(crate) const fn byte(&mut self, b: u8) {
        self.bytes[self.len as usize] = b;
        self.len += 1;
    }

    pub(crate) const fn bytes(&mut self, bs: &[u8]) {
        let mut i = 0;
        while i < bs.len() {
            self.byte(bs[i]);
            i += 1;
        }
    }

    /// `0100WRXB`, written only when a bit is set or `force` (an 8-bit
    /// operand in spl / bpl / sil / dil) asks for the empty prefix
    /// (Intel SDM Vol. 2A, §2.2.1).
    pub(crate) const fn rex(&mut self, w: bool, r: bool, x: bool, b: bool, force: bool) {
        let rex = 0x40 | (w as u8) << 3 | (r as u8) << 2 | (x as u8) << 1 | b as u8;
        if rex != 0x40 || force {
            self.byte(rex);
        }
    }

    pub(crate) const fn imm32(&mut self, v: u32) {
        self.bytes(&v.to_le_bytes());
    }

    pub(crate) const fn imm64(&mut self, v: u64) {
        self.bytes(&v.to_le_bytes());
    }

    /// A rip-relative field holding `disp` for now; [`finish`] subtracts
    /// the bytes from the field's start to the end of the instruction.
    ///
    /// [`finish`]: Builder::finish
    pub(crate) const fn rel32(&mut self, disp: i32) {
        self.rel32_at = Some(self.len);
        self.bytes(&disp.to_le_bytes());
    }

    pub(crate) const fn finish(mut self) -> Insn {
        if let Some(at) = self.rel32_at {
            let i = at as usize;
            let disp = i32::from_le_bytes([
                self.bytes[i],
                self.bytes[i + 1],
                self.bytes[i + 2],
                self.bytes[i + 3],
            ]);
            let tail = (self.len - at) as i32;
            debug_assert!(
                disp.checked_sub(tail).is_some(),
                "rip-relative displacement out of range"
            );
            let field = disp.wrapping_sub(tail).to_le_bytes();
            self.bytes[i] = field[0];
            self.bytes[i + 1] = field[1];
            self.bytes[i + 2] = field[2];
            self.bytes[i + 3] = field[3];
        }
        Insn {
            bytes: self.bytes,
            len: self.len,
            rel32_at: self.rel32_at,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rex_is_omitted_when_empty_unless_forced() {
        let mut b = Builder::new();
        b.rex(false, false, false, false, false);
        b.rex(false, false, false, false, true);
        b.rex(true, true, true, true, false);
        b.rex(true, false, false, true, false);
        assert_eq!(b.finish().as_bytes(), [0x40, 0x4F, 0x49]);
    }

    #[test]
    fn rel32_field_is_prefilled_against_the_instruction_end() {
        // the field sits 2 bytes in, followed by a 3-byte tail
        let mut b = Builder::new();
        b.bytes(&[0xAA, 0xBB]);
        b.rel32(16);
        b.bytes(&[1, 2, 3]);
        let insn = b.finish();
        assert_eq!(insn.len(), 9);
        assert!(!insn.is_empty());
        assert_eq!(insn.rel32_at(), Some(2));
        assert_eq!(insn.rel32_addend(), Some(16 - 7));
        assert_eq!(insn.as_bytes(), [0xAA, 0xBB, 9, 0, 0, 0, 1, 2, 3]);
    }

    #[test]
    fn no_rel32_field_means_no_addend() {
        let mut b = Builder::new();
        b.byte(0xC3);
        let insn = b.finish();
        assert_eq!((insn.rel32_at(), insn.rel32_addend()), (None, None));
    }

    #[test]
    fn patch_rel32_lands_on_the_target_from_the_instruction_end() {
        // a 7-byte instruction at 0x10 whose field (at 3) holds -4
        let mut code = [0u8; 0x40];
        code[0x13..0x17].copy_from_slice(&(-4i32).to_le_bytes());
        patch_rel32(&mut code, 0x13, 0x30);
        let field = i32::from_le_bytes([code[0x13], code[0x14], code[0x15], code[0x16]]);
        assert_eq!(0x17 + field as i64, 0x30);

        // backwards
        code[0x13..0x17].copy_from_slice(&(-4i32).to_le_bytes());
        patch_rel32(&mut code, 0x13, 0x08);
        let field = i32::from_le_bytes([code[0x13], code[0x14], code[0x15], code[0x16]]);
        assert_eq!(field, -0x0F);
        assert_eq!(0x17 + field as i64, 0x08);
    }
}
