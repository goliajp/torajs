//! The x64 function table: `RUNTIME_FUNCTION` entries in `.pdata`,
//! each pointing at an `UNWIND_INFO` in `.xdata` that describes what
//! the function's prolog did to `RSP` and the nonvolatile registers.
//!
//! ```text
//!   RUNTIME_FUNCTION                 UNWIND_INFO
//!   offset size name                 offset size name
//!     0     4  BeginAddress (RVA)      0     1  Version:3 | Flags:5 << 3
//!     4     4  EndAddress (RVA)        1     1  SizeOfProlog
//!     8     4  UnwindData (RVA)        2     1  CountOfCodes (slots)
//!                                      3     1  FrameRegister:4 |
//!                                                 FrameOffset:4 << 4
//!                                      4    2n  UNWIND_CODE slots, the
//!                                                 last operation first,
//!                                                 padded to an even count
//! ```
//!
//! An `UNWIND_CODE` slot is the offset in the prolog of the instruction
//! after the operation, then `UnwindOp:4 | OpInfo:4 << 4`; operations
//! that carry a size or offset take one or two more slots.
//! [`UnwindInfo::write`] encodes an `UNWIND_INFO` without an exception
//! handler or chained entry, from operations given in prolog order.

use crate::error::{ParseError, WriteError, need, prefix};
use crate::le::{put, u32_at};

/// Saves a nonvolatile integer register with a push.
pub const UWOP_PUSH_NONVOL: u8 = 0;
/// Allocates 136 bytes to 4 GiB - 8 of stack.
pub const UWOP_ALLOC_LARGE: u8 = 1;
/// Allocates 8 to 128 bytes of stack.
pub const UWOP_ALLOC_SMALL: u8 = 2;
/// Establishes the frame register.
pub const UWOP_SET_FPREG: u8 = 3;
/// Saves a nonvolatile integer register with a `mov`.
pub const UWOP_SAVE_NONVOL: u8 = 4;
/// [`UWOP_SAVE_NONVOL`] with an offset past 512 KiB.
pub const UWOP_SAVE_NONVOL_FAR: u8 = 5;
/// Saves all 128 bits of a nonvolatile xmm register.
pub const UWOP_SAVE_XMM128: u8 = 8;
/// [`UWOP_SAVE_XMM128`] with an offset past 1 MiB.
pub const UWOP_SAVE_XMM128_FAR: u8 = 9;
/// Records a machine frame pushed by an interrupt or exception.
pub const UWOP_PUSH_MACHFRAME: u8 = 10;

/// The function has an exception handler.
pub const UNW_FLAG_EHANDLER: u8 = 1;
/// The function has a termination handler.
pub const UNW_FLAG_UHANDLER: u8 = 2;
/// The `UNWIND_INFO` continues another function's.
pub const UNW_FLAG_CHAININFO: u8 = 4;

/// `RUNTIME_FUNCTION`, field for field.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct RuntimeFunction {
    /// `BeginAddress`.
    pub begin_address: u32,
    /// `EndAddress`, one past the function's last byte.
    pub end_address: u32,
    /// `UnwindData`, the RVA of the `UNWIND_INFO`.
    pub unwind_data: u32,
}

impl RuntimeFunction {
    /// On-disk size.
    pub const SIZE: usize = 12;

    /// Decode the entry at the start of `b`.
    pub fn parse(b: &[u8]) -> Result<Self, ParseError> {
        need(b, Self::SIZE)?;
        Ok(Self {
            begin_address: u32_at(b, 0),
            end_address: u32_at(b, 4),
            unwind_data: u32_at(b, 8),
        })
    }

    /// Encode to the on-disk form.
    pub fn to_bytes(&self) -> [u8; Self::SIZE] {
        let mut o = [0u8; Self::SIZE];
        put(&mut o, 0, &self.begin_address.to_le_bytes());
        put(&mut o, 4, &self.end_address.to_le_bytes());
        put(&mut o, 8, &self.unwind_data.to_le_bytes());
        o
    }
}

/// One prolog operation; registers are numbered by their hardware
/// encoding (`RAX` 0 .. `R15` 15, `XMM0` 0 .. `XMM15` 15).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum UnwindOp {
    /// `push reg`.
    PushNonvol(u8),
    /// `sub rsp, bytes`: a multiple of 8, from 8 to 4 GiB - 8.
    Alloc(u32),
    /// The frame register set to `RSP` plus the scaled frame offset.
    SetFpreg,
    /// `mov [base + offset], reg`, the offset a multiple of 8 from the
    /// lowest address of the fixed allocation.
    SaveNonvol(u8, u32),
    /// `movaps [base + offset], xmm`, the offset a multiple of 16.
    SaveXmm128(u8, u32),
    /// A machine frame, with an error code when `true`.
    PushMachframe(bool),
}

/// An operation and the offset in the prolog of the instruction after
/// the one performing it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct UnwindCode {
    /// Offset of the instruction after the operation's.
    pub end: u8,
    /// The operation.
    pub op: UnwindOp,
}

impl UnwindCode {
    /// The code's slots, the first one's second byte filled in; `None`
    /// when an operand is out of range or misaligned.
    fn slots(&self) -> Option<([u16; 3], usize)> {
        let first = |op: u8, info: u8| {
            u16::from(self.end) | (u16::from(op & 0xf) << 8) | (u16::from(info) << 12)
        };
        let reg = |r: u8| (r < 16).then_some(r);
        let scaled = |v: u32, scale: u32| {
            let s = v / scale;
            (v % scale == 0).then(|| u16::try_from(s).ok())
        };
        let lo = |v: u32| v as u16;
        let hi = |v: u32| (v >> 16) as u16;
        Some(match self.op {
            UnwindOp::PushNonvol(r) => ([first(UWOP_PUSH_NONVOL, reg(r)?), 0, 0], 1),
            UnwindOp::Alloc(n) if n < 8 || n % 8 != 0 || n > u32::MAX - 7 => return None,
            UnwindOp::Alloc(n) if n <= 128 => {
                ([first(UWOP_ALLOC_SMALL, (n / 8 - 1) as u8), 0, 0], 1)
            }
            UnwindOp::Alloc(n) => match scaled(n, 8)? {
                Some(s) => ([first(UWOP_ALLOC_LARGE, 0), s, 0], 2),
                None => ([first(UWOP_ALLOC_LARGE, 1), lo(n), hi(n)], 3),
            },
            UnwindOp::SetFpreg => ([first(UWOP_SET_FPREG, 0), 0, 0], 1),
            UnwindOp::SaveNonvol(r, off) => match scaled(off, 8)? {
                Some(s) => ([first(UWOP_SAVE_NONVOL, reg(r)?), s, 0], 2),
                None => ([first(UWOP_SAVE_NONVOL_FAR, reg(r)?), lo(off), hi(off)], 3),
            },
            UnwindOp::SaveXmm128(r, off) => match scaled(off, 16)? {
                Some(s) => ([first(UWOP_SAVE_XMM128, reg(r)?), s, 0], 2),
                None => ([first(UWOP_SAVE_XMM128_FAR, reg(r)?), lo(off), hi(off)], 3),
            },
            UnwindOp::PushMachframe(e) => ([first(UWOP_PUSH_MACHFRAME, u8::from(e)), 0, 0], 1),
        })
    }
}

/// An `UNWIND_INFO` of version 1 with no handler and no chained entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct UnwindInfo<'a> {
    /// `SizeOfProlog`.
    pub size_of_prolog: u8,
    /// `FrameRegister`, 0 for none.
    pub frame_register: u8,
    /// `FrameOffset`: the frame register is `RSP` plus 16 times this.
    pub frame_offset: u8,
    /// The prolog's operations in the order it performs them.
    pub codes: &'a [UnwindCode],
}

impl UnwindInfo<'_> {
    /// The encoded length, or why it cannot be encoded: an operand out
    /// of range or misaligned, codes out of prolog order or past its
    /// end, a frame register or offset past 4 bits
    /// ([`WriteError::BadUnwindCode`]), or more than 255 slots
    /// ([`WriteError::Overflow`]).
    pub fn len(&self) -> Result<usize, WriteError> {
        if self.frame_register > 15 || self.frame_offset > 15 {
            return Err(WriteError::BadUnwindCode);
        }
        let mut slots = 0usize;
        let mut last = 0u8;
        for c in self.codes {
            if c.end < last || c.end > self.size_of_prolog {
                return Err(WriteError::BadUnwindCode);
            }
            last = c.end;
            slots += c.slots().ok_or(WriteError::BadUnwindCode)?.1;
        }
        if slots > 255 {
            return Err(WriteError::Overflow);
        }
        Ok(4 + 2 * (slots + (slots & 1)))
    }

    /// `true` when there is no code, a prolog that saves nothing.
    pub fn is_empty(&self) -> bool {
        self.codes.is_empty()
    }

    /// Encode into the start of `out`; answers the bytes written, as
    /// [`len`](Self::len) does.
    pub fn write(&self, out: &mut [u8]) -> Result<usize, WriteError> {
        let len = self.len()?;
        let out = prefix(out, len)?;
        out.fill(0);
        out[0] = 1;
        out[1] = self.size_of_prolog;
        out[3] = self.frame_register | (self.frame_offset << 4);
        let mut at = 4;
        let mut count = 0u8;
        for c in self.codes.iter().rev() {
            let (slots, n) = c.slots().ok_or(WriteError::BadUnwindCode)?;
            for s in &slots[..n] {
                put(out, at, &s.to_le_bytes());
                at += 2;
            }
            count += n as u8;
        }
        out[2] = count;
        Ok(len)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn encoded(prolog: u8, codes: &[UnwindCode]) -> ([u8; 64], usize) {
        let mut b = [0xaa; 64];
        let info = UnwindInfo {
            size_of_prolog: prolog,
            frame_register: 0,
            frame_offset: 0,
            codes,
        };
        let n = info.write(&mut b).unwrap();
        assert_eq!(info.len(), Ok(n));
        (b, n)
    }

    const fn code(end: u8, op: UnwindOp) -> UnwindCode {
        UnwindCode { end, op }
    }

    #[test]
    fn runtime_function_round_trips() {
        let r = RuntimeFunction {
            begin_address: 0x1000,
            end_address: 0x1040,
            unwind_data: 0x3008,
        };
        assert_eq!(RuntimeFunction::parse(&r.to_bytes()), Ok(r));
        assert!(RuntimeFunction::parse(&[0; 11]).is_err());
    }

    #[test]
    fn codes_go_last_first_and_pad_to_an_even_count() {
        // push rbp; mov rbp, rsp; push rsi; sub rsp, 0x28
        let (b, n) = encoded(
            9,
            &[
                code(1, UnwindOp::PushNonvol(5)),
                code(5, UnwindOp::PushNonvol(6)),
                code(9, UnwindOp::Alloc(0x28)),
            ],
        );
        assert_eq!(&b[..n], [1, 9, 3, 0, 9, 0x42, 5, 0x60, 1, 0x50, 0, 0]);
    }

    #[test]
    fn sizes_and_offsets_take_their_shortest_form() {
        let (b, n) = encoded(0, &[code(0, UnwindOp::Alloc(136))]);
        assert_eq!(&b[..n], [1, 0, 2, 0, 0, 0x01, 17, 0]);
        let (b, n) = encoded(0, &[code(0, UnwindOp::Alloc(0x80000))]);
        assert_eq!(&b[..n], [1, 0, 3, 0, 0, 0x11, 0, 0, 8, 0, 0, 0]);
        let (b, n) = encoded(0, &[code(0, UnwindOp::SaveXmm128(6, 0x20))]);
        assert_eq!(&b[..n], [1, 0, 2, 0, 0, 0x68, 2, 0]);
        let (b, n) = encoded(0, &[code(0, UnwindOp::SaveXmm128(15, 0x10_0000))]);
        assert_eq!(&b[..n], [1, 0, 3, 0, 0, 0xf9, 0, 0, 0x10, 0, 0, 0]);
        let (b, n) = encoded(0, &[code(0, UnwindOp::SaveNonvol(3, 0x80000))]);
        assert_eq!(&b[..n], [1, 0, 3, 0, 0, 0x35, 0, 0, 8, 0, 0, 0]);
    }

    #[test]
    fn refuses_what_has_no_encoding() {
        let bad = |prolog, c: UnwindCode| {
            let info = UnwindInfo {
                size_of_prolog: prolog,
                frame_register: 0,
                frame_offset: 0,
                codes: &[c],
            };
            info.write(&mut [0; 64])
        };
        let e = Err(WriteError::BadUnwindCode);
        assert_eq!(bad(4, code(4, UnwindOp::Alloc(0))), e);
        assert_eq!(bad(4, code(4, UnwindOp::Alloc(12))), e);
        assert_eq!(bad(4, code(4, UnwindOp::SaveXmm128(6, 8))), e);
        assert_eq!(bad(4, code(4, UnwindOp::PushNonvol(16))), e);
        assert_eq!(bad(3, code(4, UnwindOp::PushNonvol(5))), e);
        let info = UnwindInfo {
            size_of_prolog: 2,
            frame_register: 0,
            frame_offset: 0,
            codes: &[
                code(2, UnwindOp::SetFpreg),
                code(1, UnwindOp::PushNonvol(5)),
            ],
        };
        assert_eq!(info.len(), e);
        let many = [code(0, UnwindOp::PushNonvol(3)); 256];
        let info = UnwindInfo {
            size_of_prolog: 0,
            frame_register: 0,
            frame_offset: 0,
            codes: &many,
        };
        assert_eq!(info.len(), Err(WriteError::Overflow));
        let short = UnwindInfo {
            codes: &many[..2],
            ..info
        };
        assert!(matches!(
            short.write(&mut [0; 7]),
            Err(WriteError::BufferTooShort { need: 8, got: 7 })
        ));
    }
}
