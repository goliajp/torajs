//! `CERTIFICATE` blocks of a PEM text (RFC 7468 §2, §5).
//!
//! The decoder accepts what Go's `CertPool.AppendCertsFromPEM` accepts:
//! a block starts at a line `-----BEGIN CERTIFICATE-----` and ends at a
//! line `-----END CERTIFICATE-----`, each of which may carry trailing
//! spaces, tabs or a carriage return; between them is standard base64
//! with padding, split over lines in any way and with spaces and tabs
//! ignored. Text outside blocks is skipped, and so are blocks of any
//! other label, blocks with RFC 1421 headers (a line holding `:`), blocks
//! whose base64 is malformed, and blocks with no end line.
//!
//! ```
//! use torajs_trust_roots::pem;
//!
//! let text = b"junk\n-----BEGIN CERTIFICATE-----\nMAA=\n-----END CERTIFICATE-----\n\
//!              -----BEGIN CERTIFICATE-----\nM@A=\n-----END CERTIFICATE-----\n";
//! let mut found = Vec::new();
//! assert_eq!(pem::decode(text, &mut |der| found.push(der.to_vec())), 1);
//! assert_eq!(found, [vec![0x30, 0x00]]);
//! ```

use alloc::vec::Vec;

const BEGIN: &[u8] = b"-----BEGIN CERTIFICATE-----";
const END: &[u8] = b"-----END CERTIFICATE-----";

/// Calls `sink` with the decoded contents of every well-formed
/// `CERTIFICATE` block of `text`, in order, and returns how many there
/// were. The bytes passed to `sink` are only valid during the call.
pub fn decode(text: &[u8], sink: &mut dyn FnMut(&[u8])) -> usize {
    let mut base64 = Vec::new();
    let mut der = Vec::new();
    let mut inside = false;
    let mut bad = false;
    let mut count = 0;
    for line in text.split(|&b| b == b'\n') {
        let line = trim_end(line);
        if line == BEGIN {
            inside = true;
            bad = false;
            base64.clear();
            continue;
        }
        if !inside {
            continue;
        }
        if line == END {
            inside = false;
            der.clear();
            if !bad && decode_base64(&base64, &mut der) {
                sink(&der);
                count += 1;
            }
        } else if line.starts_with(b"-----") {
            inside = false;
        } else {
            for &b in line {
                match b {
                    b' ' | b'\t' => {}
                    b':' => bad = true,
                    _ => base64.push(b),
                }
            }
        }
    }
    count
}

fn trim_end(mut line: &[u8]) -> &[u8] {
    while let [rest @ .., b' ' | b'\t' | b'\r'] = line {
        line = rest;
    }
    line
}

fn value(c: u8) -> Option<u32> {
    Some(u32::from(match c {
        b'A'..=b'Z' => c - b'A',
        b'a'..=b'z' => c - b'a' + 26,
        b'0'..=b'9' => c - b'0' + 52,
        b'+' => 62,
        b'/' => 63,
        _ => return None,
    }))
}

// standard base64 with padding (RFC 4648 §4); bits left over in the last
// symbol need not be zero, as in Go's StdEncoding
fn decode_base64(input: &[u8], out: &mut Vec<u8>) -> bool {
    let (quads, rest) = input.as_chunks::<4>();
    if quads.is_empty() || !rest.is_empty() {
        return false;
    }
    let last = quads.len() - 1;
    for (i, quad) in quads.iter().enumerate() {
        let pad = match quad {
            [_, _, b'=', b'='] => 2,
            [_, _, _, b'='] => 1,
            _ => 0,
        };
        if pad > 0 && i != last {
            return false;
        }
        let mut acc = 0u32;
        for (j, &c) in quad[..4 - pad].iter().enumerate() {
            match value(c) {
                Some(v) => acc |= v << (18 - 6 * j),
                None => return false,
            }
        }
        out.extend_from_slice(&acc.to_be_bytes()[1..4 - pad]);
    }
    true
}

#[cfg(test)]
mod tests {
    use super::{decode, decode_base64};
    use std::vec::Vec;

    fn blocks(text: &[u8]) -> Vec<Vec<u8>> {
        let mut found = Vec::new();
        decode(text, &mut |der| found.push(der.to_vec()));
        found
    }

    #[test]
    fn base64_vectors() {
        // RFC 4648 §10
        for (enc, dec) in [
            (&b"Zg=="[..], &b"f"[..]),
            (b"Zm8=", b"fo"),
            (b"Zm9v", b"foo"),
            (b"Zm9vYg==", b"foob"),
            (b"Zm9vYmE=", b"fooba"),
            (b"Zm9vYmFy", b"foobar"),
        ] {
            let mut out = Vec::new();
            assert!(decode_base64(enc, &mut out));
            assert_eq!(out, dec);
        }
        for bad in [
            &b""[..],
            b"Zg=",
            b"Zg",
            b"Z===",
            b"Zg==Zg==",
            b"Zm9-",
            b"=Zm9",
        ] {
            assert!(!decode_base64(bad, &mut Vec::new()), "{bad:?}");
        }
    }

    #[test]
    fn line_shapes() {
        let text = b"-----BEGIN CERTIFICATE----- \r\n Zm9v\tYmFy\r\nZg\n==\n-----END CERTIFICATE-----\t\r\n";
        assert_eq!(blocks(text), [b"foobarf".to_vec()]);
        // no trailing newline at the end of the text
        let text = b"-----BEGIN CERTIFICATE-----\nZm9v\n-----END CERTIFICATE-----";
        assert_eq!(blocks(text), [b"foo".to_vec()]);
    }

    #[test]
    fn skipped_blocks() {
        let good = b"-----BEGIN CERTIFICATE-----\nZm9v\n-----END CERTIFICATE-----\n";
        let skipped: [&[u8]; 6] = [
            // another label
            b"-----BEGIN TRUSTED CERTIFICATE-----\nZm9v\n-----END TRUSTED CERTIFICATE-----\n",
            // headers
            b"-----BEGIN CERTIFICATE-----\nProc-Type: 4,ENCRYPTED\n\nZm9v\n-----END CERTIFICATE-----\n",
            // malformed base64
            b"-----BEGIN CERTIFICATE-----\nZm9\n-----END CERTIFICATE-----\n",
            // an end line of another label closes the block
            b"-----BEGIN CERTIFICATE-----\nZm9v\n-----END X509 CRL-----\n",
            // leading space on the begin line
            b" -----BEGIN CERTIFICATE-----\nZm9v\n-----END CERTIFICATE-----\n",
            // no end line before the next begin line
            b"-----BEGIN CERTIFICATE-----\nZm9vYmFy\n",
        ];
        for s in skipped {
            let text = [s, good, s].concat();
            assert_eq!(blocks(&text), [b"foo".to_vec()], "{s:?}");
        }
        assert_eq!(blocks(b""), Vec::<Vec<u8>>::new());
        assert_eq!(blocks(&[0xff, 0x00, b'\n', 0x80]), Vec::<Vec<u8>>::new());
    }
}
