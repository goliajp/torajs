//! The shape the Big5 (§11.1.1), Shift_JIS (§12.3.1) and EUC-KR
//! (§13.1.1) decoders share: a leading byte waits for the byte after
//! it, an ASCII byte that cannot follow it goes back to the queue and
//! comes out as itself, and a leading byte left at the end of the queue
//! is one error.

use alloc::vec::Vec;

use crate::{DecodeError, error, push_char};

/// What the handler does with a byte while no leading byte waits.
pub(crate) enum Single {
    /// Return this code point.
    Char(char),
    /// Keep the byte as the leading byte.
    Lead,
    /// Return error.
    Error,
}

/// The code points a leading byte and the byte after it decode to: one,
/// or for Big5's four pointers two; `None` is the handler's error.
pub(crate) type Pair = Option<(char, Option<char>)>;

/// Decode `input` with the leading byte `lead` (0 for none) carried in
/// and out, `single` answering for a byte without one and `pair` for a
/// leading byte and the next.
pub(crate) fn decode(
    lead: &mut u8,
    input: &[u8],
    last: bool,
    fatal: bool,
    out: &mut Vec<u8>,
    single: fn(u8) -> Single,
    pair: fn(u8, u8) -> Pair,
) -> Result<(), DecodeError> {
    out.reserve(input.len() + input.len() / 2);
    for &b in input {
        let leading = core::mem::take(lead);
        if leading != 0 {
            match pair(leading, b) {
                Some((c, second)) => {
                    push_char(out, c);
                    if let Some(c) = second {
                        push_char(out, c);
                    }
                }
                None => {
                    error(out, fatal)?;
                    // restored, an ASCII byte decodes as itself
                    if b.is_ascii() {
                        out.push(b);
                    }
                }
            }
            continue;
        }
        match single(b) {
            Single::Char(c) => push_char(out, c),
            Single::Lead => *lead = b,
            Single::Error => error(out, fatal)?,
        }
    }
    if last && *lead != 0 {
        *lead = 0;
        error(out, fatal)?;
    }
    Ok(())
}

/// A decoder whose whole state is one leading byte.
macro_rules! lead_decoder {
    ($(#[$doc:meta])* $name:ident, $leads:pat, $single:path, $pair:path) => {
        $(#[$doc])*
        #[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
        pub struct $name {
            /// The leading byte, 0x00 when unset.
            lead: u8,
        }

        impl $name {
            /// The state as four bytes, for a caller that keeps it
            /// outside the decoder: the leading byte (0 for none), then
            /// three zeros.
            pub fn to_bytes(self) -> [u8; 4] {
                [self.lead, 0, 0, 0]
            }

            /// The state [`Self::to_bytes`] wrote. A first byte that
            /// cannot lead reads as none, and the other three are
            /// ignored.
            pub fn from_bytes(b: [u8; 4]) -> Self {
                $name {
                    lead: if matches!(b[0], $leads) { b[0] } else { 0 },
                }
            }

            /// Decode the chunk `input`, appending UTF-8 to `out`;
            /// `last` marks the end of the queue.
            pub fn decode(
                &mut self,
                input: &[u8],
                last: bool,
                fatal: bool,
                out: &mut Vec<u8>,
            ) -> Result<(), DecodeError> {
                crate::lead::decode(&mut self.lead, input, last, fatal, out, $single, $pair)
            }
        }
    };
}

pub(crate) use lead_decoder;
