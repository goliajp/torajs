//! `process.stdout.write` of a payload that is not plain ASCII: the
//! Latin-1 / UTF-16 code units written as UTF-8, the way
//! `console.log` writes them (a lone surrogate as U+FFFD), into the
//! shared stdout buffer a chunk at a time.

use crate::layout::{STR_DATA_OFF, STR_LEN_OFF};
use crate::print::{
    header_is_latin1, iter_utf16_codepoints, write_utf8_for_codepoint, write_utf8_for_output,
};

unsafe extern "C" {
    fn __torajs_io_write_stdout(buf: *const u8, len: u64);
}

const CHUNK: usize = 256;

/// A fixed buffer that hands `sink` every full chunk and the rest on
/// [`Chunks::finish`].
struct Chunks<F: FnMut(&[u8])> {
    buf: [u8; CHUNK],
    len: usize,
    sink: F,
}

impl<F: FnMut(&[u8])> Chunks<F> {
    fn push(&mut self, b: u8) {
        if self.len == CHUNK {
            (self.sink)(&self.buf);
            self.len = 0;
        }
        // `get_mut`, not `[]`: the guard above keeps the index in range,
        // and a bounds-check panic would carry a location record
        if let Some(slot) = self.buf.get_mut(self.len) {
            *slot = b;
            self.len += 1;
        }
    }

    fn finish(mut self) {
        if let Some(rest) = self.buf.get(..self.len)
            && !rest.is_empty()
        {
            (self.sink)(rest);
        }
    }
}

/// Feed the UTF-8 form of a Str payload to `sink`, in pieces of at
/// most [`CHUNK`] bytes. `bytes` is one byte per code unit when
/// `is_latin1`, UTF-16LE otherwise.
pub fn transcode_utf8(bytes: &[u8], is_latin1: bool, sink: impl FnMut(&[u8])) {
    let mut out = Chunks {
        buf: [0; CHUNK],
        len: 0,
        sink,
    };
    if is_latin1 {
        for &b in bytes {
            write_utf8_for_codepoint(b as u32, |u| out.push(u));
        }
    } else {
        iter_utf16_codepoints(bytes, |cp| write_utf8_for_output(cp, |u| out.push(u)));
    }
    out.finish();
}

/// Write `s` to the stdout buffer as UTF-8, no line end.
///
/// # Safety
/// `s` is a live Str cell (not a view).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_str_write_out_utf8(s: *const u8) {
    let length = unsafe { (s.add(STR_LEN_OFF) as *const u32).read() } as usize;
    let is_latin1 = unsafe { header_is_latin1(s) };
    let payload = if is_latin1 { length } else { length * 2 };
    let bytes = unsafe { core::slice::from_raw_parts(s.add(STR_DATA_OFF), payload) };
    transcode_utf8(bytes, is_latin1, |chunk| unsafe {
        __torajs_io_write_stdout(chunk.as_ptr(), chunk.len() as u64)
    });
}

#[cfg(test)]
mod tests {
    use super::transcode_utf8;
    use alloc::vec::Vec;

    fn utf8(bytes: &[u8], is_latin1: bool) -> Vec<u8> {
        let mut out = Vec::new();
        transcode_utf8(bytes, is_latin1, |c| out.extend_from_slice(c));
        out
    }

    fn utf16(units: &[u16]) -> Vec<u8> {
        units.iter().flat_map(|u| u.to_le_bytes()).collect()
    }

    #[test]
    fn latin1_supplement_writes_two_bytes() {
        assert_eq!(utf8(b"caf\xE9", true), "café".as_bytes());
    }

    #[test]
    fn utf16_bmp_and_pair_write_their_scalars() {
        let units: Vec<u16> = "\u{2714} ok \u{1F600}\n".encode_utf16().collect();
        assert_eq!(
            utf8(&utf16(&units), false),
            "\u{2714} ok \u{1F600}\n".as_bytes()
        );
    }

    #[test]
    fn a_lone_surrogate_writes_the_replacement_character() {
        assert_eq!(
            utf8(&utf16(&[0x61, 0xD800, 0x62]), false),
            "a\u{FFFD}b".as_bytes()
        );
    }

    #[test]
    fn output_spanning_chunks_stays_whole() {
        let src: Vec<u8> = core::iter::repeat_n(0xE9u8, 300).collect();
        let want: Vec<u8> = "\u{E9}".repeat(300).into_bytes();
        assert_eq!(utf8(&src, true), want);
    }
}
