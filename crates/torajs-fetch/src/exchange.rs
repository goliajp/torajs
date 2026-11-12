//! How a request crosses in from the injected `fetch` and a response
//! crosses back out to it.
//!
//! In: the method (a token), the header lines (`name: value`, one per
//! `\n`, every code unit at most 0xFF: the `Headers` checks hold them
//! to bytes) and the body (any string, sent as UTF-8 with each lone
//! surrogate replaced, as USVString conversion replaces it).
//!
//! Out: one string the injected `Response` reads back:
//!
//! ```text
//! <status>\n<redirects followed>\n<header count>\n<url>\n<status text>\n
//! <name>:<value>\n   (header count times)
//! <body>
//! ```
//!
//! The status line, the URL and the headers are bytes, each read as the
//! code unit of its value (isomorphic decode); the body is decoded as
//! UTF-8 with replacement, as `text()` decodes it. None of the head
//! holds a `\n`: a header line never does, and a URL or a reason phrase
//! is one line of the exchange.

use core::ffi::c_void;
use std::ffi::CString;

use torajs_syscall::HttpResponse;

unsafe extern "C" {
    fn __torajs_str_wtf8_into(s: *const u8, buf: *mut u8, cap: u32) -> u32;
}

/// The WTF-8 spelling of the Str `s`.
///
/// # Safety
///
/// `s` is a live Str.
pub(crate) unsafe fn wtf8(s: *mut c_void) -> Vec<u8> {
    let mut buf = vec![0u8; 64];
    let n = unsafe { __torajs_str_wtf8_into(s as *const u8, buf.as_mut_ptr(), 64) } as usize;
    if n > buf.len() {
        buf.resize(n, 0);
        unsafe { __torajs_str_wtf8_into(s as *const u8, buf.as_mut_ptr(), n as u32) };
    }
    buf.truncate(n);
    buf
}

/// WTF-8 as UTF-8: each lone surrogate's three bytes become U+FFFD's.
pub(crate) fn scalar_values(mut b: Vec<u8>) -> Vec<u8> {
    let mut i = 0;
    while i + 2 < b.len() {
        if b[i] == 0xED && b[i + 1] >= 0xA0 {
            b[i..i + 3].copy_from_slice(&[0xEF, 0xBF, 0xBD]);
            i += 3;
        } else {
            i += 1;
        }
    }
    b
}

/// The bytes of a string whose code points are all at most 0xFF, one
/// byte each.
pub(crate) fn bytes_of_latin1(wtf8: &[u8]) -> Vec<u8> {
    String::from_utf8_lossy(wtf8)
        .chars()
        .map(|c| c as u32 as u8)
        .collect()
}

/// The header lines, each a C string; a line with no value is spelled
/// `name;`, as libcurl takes an empty header.
pub(crate) fn header_lines(block: &[u8]) -> Vec<CString> {
    (block.split(|&b| b == b'\n'))
        .filter(|l| !l.is_empty())
        .map(|l| {
            let mut l = l.to_vec();
            if l.ends_with(b": ") {
                l.truncate(l.len() - 2);
                l.push(b';');
            }
            l.retain(|&b| b != 0);
            // SAFETY: NULs were removed
            unsafe { CString::from_vec_unchecked(l) }
        })
        .collect()
}

/// Append `bytes` to `out`, each byte as the code point of its value.
fn push_isomorphic(out: &mut String, bytes: &[u8]) {
    out.extend(bytes.iter().map(|&b| b as char));
}

/// The string the injected `Response` reads a response back from.
pub(crate) fn encode(resp: &HttpResponse) -> String {
    let mut out = String::new();
    out.push_str(&resp.status.to_string());
    out.push('\n');
    out.push_str(&resp.redirects.to_string());
    out.push('\n');
    out.push_str(&resp.headers.len().to_string());
    out.push('\n');
    push_isomorphic(&mut out, &resp.url);
    out.push('\n');
    push_isomorphic(&mut out, &resp.status_text);
    out.push('\n');
    for (name, value) in &resp.headers {
        push_isomorphic(&mut out, name);
        out.push(':');
        push_isomorphic(&mut out, value);
        out.push('\n');
    }
    out.push_str(&String::from_utf8_lossy(&resp.body));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_lone_surrogate_becomes_the_replacement_character() {
        let lone = vec![b'a', 0xED, 0xA0, 0x80, b'b'];
        assert_eq!(scalar_values(lone), "a\u{FFFD}b".as_bytes());
        let pair = "\u{1F600}".as_bytes().to_vec();
        assert_eq!(scalar_values(pair.clone()), pair);
    }

    #[test]
    fn latin1_code_points_are_bytes() {
        assert_eq!(bytes_of_latin1("a\u{e9}".as_bytes()), vec![b'a', 0xE9]);
    }

    #[test]
    fn an_empty_value_is_spelled_with_a_semicolon() {
        let lines = header_lines(b"a: 1\nx-empty: \n");
        assert_eq!(lines[0].as_bytes(), b"a: 1");
        assert_eq!(lines[1].as_bytes(), b"x-empty;");
    }

    #[test]
    fn a_response_reads_back_head_then_body() {
        let resp = HttpResponse {
            status: 404,
            status_text: b"Not Found".to_vec(),
            url: b"http://h/x".to_vec(),
            redirects: 1,
            headers: vec![(b"Content-Type".to_vec(), vec![b'a', 0xE9])],
            body: "\u{e9}t\u{e9}".as_bytes().to_vec(),
        };
        assert_eq!(
            encode(&resp),
            "404\n1\n1\nhttp://h/x\nNot Found\nContent-Type:a\u{e9}\n\u{e9}t\u{e9}"
        );
    }
}
