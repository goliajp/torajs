//! The UTF-8 encoder and decoder behind `TextEncoder` / `TextDecoder`
//! (WHATWG Encoding §8, §10.1 UTF-8). Bytes in, bytes out: the string
//! side arrives as WTF-8 (a Str's code units, lone surrogates in their
//! three-byte form), so nothing here knows about a heap cell and the
//! whole decision surface is reachable from unit tests. The kernels
//! that read the cells and mint the results are in
//! [`crate::text_codec_ffi`].
//!
//! - Encoding is the USVString conversion of the string followed by
//!   UTF-8: a lone surrogate becomes U+FFFD, whose UTF-8 form is as
//!   long as the surrogate's WTF-8 form, so the output length is the
//!   input length.
//! - Decoding replaces each maximal subpart of an ill-formed sequence
//!   with one U+FFFD (§10.1.1's decoder, which `core::str::from_utf8`'s
//!   `error_len` reports exactly), and in streaming mode keeps an
//!   incomplete trailing sequence, at most three bytes, for the next
//!   call.

/// U+FFFD in UTF-8.
const REPLACEMENT: [u8; 3] = [0xEF, 0xBF, 0xBD];
/// U+FEFF in UTF-8.
const BOM: [u8; 3] = [0xEF, 0xBB, 0xBF];

/// The labels of UTF-8 (Encoding §4.2), already lowercase.
const UTF8_LABELS: [&[u8]; 6] = [
    b"unicode-1-1-utf-8",
    b"unicode11utf8",
    b"unicode20utf8",
    b"utf-8",
    b"utf8",
    b"x-unicode20utf8",
];

/// Encoding §4.2 "get an encoding", for UTF-8 alone: strip leading and
/// trailing ASCII whitespace, then match ASCII case-insensitively.
pub fn is_utf8_label(label: &[u8]) -> bool {
    let ws = |b: &u8| matches!(b, b'\t' | b'\n' | b'\x0C' | b'\r' | b' ');
    let start = label.iter().position(|b| !ws(b)).unwrap_or(label.len());
    let end = label.iter().rposition(|b| !ws(b)).map_or(start, |i| i + 1);
    let label = &label[start..end];
    (UTF8_LABELS.iter()).any(|l| l.eq_ignore_ascii_case(label))
}

/// The byte length of the WTF-8 sequence led by `lead`.
const fn seq_len(lead: u8) -> usize {
    match lead {
        0x00..=0x7F => 1,
        0x80..=0xDF => 2,
        0xE0..=0xEF => 3,
        _ => 4,
    }
}

/// Whether the three-byte sequence at `seq` spells a surrogate.
fn is_surrogate(seq: &[u8]) -> bool {
    seq[0] == 0xED && seq[1] >= 0xA0
}

/// `encode(input)`: the UTF-8 bytes of the string whose WTF-8 spelling
/// is `wtf8`.
pub fn encode(wtf8: &[u8]) -> Vec<u8> {
    let mut out = wtf8.to_vec();
    let mut i = 0;
    while i < out.len() {
        let n = seq_len(out[i]);
        if n == 3 && is_surrogate(&out[i..i + 3]) {
            out[i..i + 3].copy_from_slice(&REPLACEMENT);
        }
        i += n;
    }
    out
}

/// `encodeInto(source, destination)`: as many whole code points of the
/// string as fit, written into `dest`. Answers `(read, written)`: the
/// UTF-16 code units consumed and the bytes written.
pub fn encode_into(wtf8: &[u8], dest: &mut [u8]) -> (usize, usize) {
    let (mut read, mut written, mut i) = (0, 0, 0);
    while i < wtf8.len() {
        let n = seq_len(wtf8[i]);
        if written + n > dest.len() {
            break;
        }
        let seq = &wtf8[i..i + n];
        let bytes = if n == 3 && is_surrogate(seq) {
            &REPLACEMENT[..]
        } else {
            seq
        };
        dest[written..written + n].copy_from_slice(bytes);
        written += n;
        read += if n == 4 { 2 } else { 1 };
        i += n;
    }
    (read, written)
}

/// The UTF-8 length of the first `units` UTF-16 code units of the
/// string whose WTF-8 spelling is `wtf8`, where `units` ends on a code
/// point boundary (an [`encode_into`] answer).
pub fn utf8_len_of_units(wtf8: &[u8], units: usize) -> usize {
    let (mut seen, mut i) = (0, 0);
    while seen < units && i < wtf8.len() {
        let n = seq_len(wtf8[i]);
        seen += if n == 4 { 2 } else { 1 };
        i += n;
    }
    i
}

/// A decoder's state between `decode` calls (Encoding §8.2.1's
/// decoder, I/O queue, BOM seen and do-not-flush).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DecodeState {
    /// The incomplete sequence a streaming call left, `pending[..len]`.
    pub pending: [u8; 3],
    pub pending_len: u8,
    pub bom_seen: bool,
    pub do_not_flush: bool,
}

/// The options of one `decode` call and of its decoder.
#[derive(Clone, Copy, Debug)]
pub struct DecodeFlags {
    pub fatal: bool,
    pub ignore_bom: bool,
    pub stream: bool,
}

/// A `fatal` decoder met an ill-formed sequence.
#[derive(Debug, PartialEq, Eq)]
pub struct DecodeError;

/// Encoding §8.2.1 `decode(input, options)` steps 1-5 for UTF-8: the
/// UTF-8 bytes of the code points this call outputs.
pub fn decode(
    state: &mut DecodeState,
    input: &[u8],
    flags: DecodeFlags,
) -> Result<Vec<u8>, DecodeError> {
    if !state.do_not_flush {
        *state = DecodeState::default();
    }
    state.do_not_flush = flags.stream;
    let joined;
    let bytes = if state.pending_len == 0 {
        input
    } else {
        let mut v = state.pending[..state.pending_len as usize].to_vec();
        v.extend_from_slice(input);
        joined = v;
        &joined[..]
    };
    state.pending_len = 0;
    let mut out = Vec::with_capacity(bytes.len());
    let mut rest = bytes;
    loop {
        match core::str::from_utf8(rest) {
            Ok(_) => {
                out.extend_from_slice(rest);
                break;
            }
            Err(e) => {
                let (valid, tail) = rest.split_at(e.valid_up_to());
                out.extend_from_slice(valid);
                match e.error_len() {
                    Some(n) => {
                        if flags.fatal {
                            return Err(DecodeError);
                        }
                        out.extend_from_slice(&REPLACEMENT);
                        rest = &tail[n..];
                    }
                    None if flags.stream => {
                        state.pending[..tail.len()].copy_from_slice(tail);
                        state.pending_len = tail.len() as u8;
                        break;
                    }
                    None => {
                        if flags.fatal {
                            return Err(DecodeError);
                        }
                        out.extend_from_slice(&REPLACEMENT);
                        break;
                    }
                }
            }
        }
    }
    if !flags.ignore_bom && !state.bom_seen && !out.is_empty() {
        state.bom_seen = true;
        if out.starts_with(&BOM) {
            out.drain(..3);
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    const PLAIN: DecodeFlags = DecodeFlags {
        fatal: false,
        ignore_bom: false,
        stream: false,
    };
    const STREAM: DecodeFlags = DecodeFlags {
        stream: true,
        ..PLAIN
    };

    fn decoded(input: &[u8], flags: DecodeFlags) -> Result<String, DecodeError> {
        let mut st = DecodeState::default();
        decode(&mut st, input, flags).map(|v| String::from_utf8(v).expect("utf-8 out"))
    }

    #[test]
    fn labels_strip_ascii_whitespace_and_fold_ascii_case() {
        for l in [
            "utf-8",
            "UTF8",
            "\t\n\x0C\r unicode-1-1-UTF-8 \r",
            "X-Unicode20UTF8",
        ] {
            assert!(is_utf8_label(l.as_bytes()), "{l:?}");
        }
        for l in [
            "",
            "foo",
            "utf-16",
            "\u{a0}utf-8",
            "utf-8\0",
            "utf 8",
            "\u{212a}",
        ] {
            assert!(!is_utf8_label(l.as_bytes()), "{l:?}");
        }
    }

    #[test]
    fn encode_replaces_lone_surrogates_only() {
        // a pair is one four-byte sequence in WTF-8 already
        assert_eq!(
            encode("h\u{e9}\u{1F600}".as_bytes()),
            "h\u{e9}\u{1F600}".as_bytes()
        );
        // a lone high, then a lone low
        let wtf8 = [b'a', 0xED, 0xA0, 0x80, 0xED, 0xB0, 0x80, b'b'];
        assert_eq!(encode(&wtf8), "a\u{FFFD}\u{FFFD}b".as_bytes());
        // U+D7FF is no surrogate
        assert_eq!(encode("\u{D7FF}".as_bytes()), "\u{D7FF}".as_bytes());
    }

    #[test]
    fn encode_into_writes_whole_code_points() {
        let s = "a\u{1F600}b".as_bytes();
        let mut buf = [0u8; 4];
        assert_eq!(encode_into(s, &mut buf), (1, 1));
        let mut buf = [0u8; 5];
        assert_eq!(encode_into(s, &mut buf), (3, 5));
        assert_eq!(&buf, "a\u{1F600}".as_bytes());
        let mut buf = [0u8; 0];
        assert_eq!(encode_into(s, &mut buf), (0, 0));
        let lone = [0xED, 0xA0, 0x80, b'x'];
        let mut buf = [0u8; 8];
        assert_eq!(encode_into(&lone, &mut buf), (2, 4));
        assert_eq!(&buf[..4], "\u{FFFD}x".as_bytes());
    }

    #[test]
    fn written_follows_from_read() {
        let s = "a\u{e9}\u{1F600}\u{4e2d}".as_bytes();
        for (units, bytes) in [(0, 0), (1, 1), (2, 3), (4, 7), (5, 10)] {
            assert_eq!(utf8_len_of_units(s, units), bytes);
        }
    }

    #[test]
    fn maximal_subparts_become_one_replacement_each() {
        let input = [
            0xF0, 0x80, 0x80, 0x41, 0xE0, 0xA0, 0x41, 0xED, 0xA0, 0x80, 0xC0, 0xAF, 0xF4, 0x90,
            0x80, 0x80, 0xFF,
        ];
        let want = "\u{FFFD}\u{FFFD}\u{FFFD}A\u{FFFD}A".to_string() + &"\u{FFFD}".repeat(10);
        assert_eq!(decoded(&input, PLAIN), Ok(want));
        assert_eq!(decoded(&[0xE2, 0x82], PLAIN), Ok("\u{FFFD}".into()));
    }

    #[test]
    fn fatal_refuses_any_error() {
        let fatal = DecodeFlags {
            fatal: true,
            ..PLAIN
        };
        assert_eq!(decoded(&[0x41, 0xFF], fatal), Err(DecodeError));
        assert_eq!(decoded(&[0xE2, 0x82], fatal), Err(DecodeError));
        assert_eq!(decoded(&[0xE2, 0x82, 0xAC], fatal), Ok("\u{20AC}".into()));
    }

    #[test]
    fn the_bom_goes_once_unless_ignored() {
        let two = [0xEF, 0xBB, 0xBF, 0xEF, 0xBB, 0xBF, 0x41];
        assert_eq!(decoded(&two, PLAIN), Ok("\u{FEFF}A".into()));
        let keep = DecodeFlags {
            ignore_bom: true,
            ..PLAIN
        };
        assert_eq!(decoded(&two, keep), Ok("\u{FEFF}\u{FEFF}A".into()));
    }

    #[test]
    fn a_stream_keeps_a_split_sequence() {
        let mut st = DecodeState::default();
        let mut out = Vec::new();
        for b in [0xEF, 0xBB, 0xBF, 0xF0, 0x9F, 0x98, 0x80, 0x41] {
            out.extend(decode(&mut st, &[b], STREAM).expect("decodes"));
        }
        out.extend(decode(&mut st, &[], PLAIN).expect("flushes"));
        assert_eq!(out, "\u{1F600}A".as_bytes());
        // an incomplete tail at the flush is one replacement
        let mut st = DecodeState::default();
        assert_eq!(decode(&mut st, &[0xE2, 0x82], STREAM), Ok(Vec::new()));
        assert_eq!(decode(&mut st, &[], PLAIN), Ok(REPLACEMENT.to_vec()));
        // and the call after a flush starts over: the BOM is stripped again
        assert_eq!(decode(&mut st, &BOM, PLAIN), Ok(Vec::new()));
    }
}
