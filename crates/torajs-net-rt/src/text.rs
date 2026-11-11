//! Strings across the kernel boundary. Going in, a string is either
//! text, sent as UTF-8, or bytes spelled as a Latin-1 string (one code
//! unit per byte, as Node's `latin1` encoding writes them). Coming out,
//! every string is Latin-1: header values and bodies are bytes, and the
//! module decodes a body as its reader asks.

use torajs_abi::str::STR_HDR_SIZE;

#[cfg(not(test))]
unsafe extern "C" {
    /// torajs-str: the WTF-8 spelling of any string cell into
    /// `buf[..cap]`, answering its full length.
    fn __torajs_str_wtf8_into(s: *const u8, buf: *mut u8, cap: u32) -> u32;
    fn __torajs_str_alloc_pooled_enc(len: u64, is_latin1: i64) -> *mut u8;
    fn __torajs_arr_alloc(initial_cap: u64) -> *mut u8;
    fn __torajs_arr_push(arr: *mut u8, val: i64) -> *mut u8;
}

#[cfg(test)]
unsafe extern "C" fn __torajs_str_wtf8_into(_s: *const u8, _buf: *mut u8, _cap: u32) -> u32 {
    panic!("torajs-net-rt test stub: __torajs_str_wtf8_into");
}

#[cfg(test)]
unsafe extern "C" fn __torajs_str_alloc_pooled_enc(_len: u64, _is_latin1: i64) -> *mut u8 {
    panic!("torajs-net-rt test stub: __torajs_str_alloc_pooled_enc");
}

#[cfg(test)]
unsafe extern "C" fn __torajs_arr_alloc(_cap: u64) -> *mut u8 {
    panic!("torajs-net-rt test stub: __torajs_arr_alloc");
}

#[cfg(test)]
unsafe extern "C" fn __torajs_arr_push(_arr: *mut u8, _val: i64) -> *mut u8 {
    panic!("torajs-net-rt test stub: __torajs_arr_push");
}

/// A string's WTF-8 spelling.
///
/// # Safety
/// `s` is a live string cell.
pub unsafe fn wtf8(s: *const u8) -> Vec<u8> {
    let len = unsafe { __torajs_str_wtf8_into(s, core::ptr::null_mut(), 0) };
    let mut out = vec![0u8; len as usize];
    unsafe { __torajs_str_wtf8_into(s, out.as_mut_ptr(), len) };
    out
}

/// A string as UTF-8 text, a lone surrogate written as U+FFFD the way
/// Node encodes one.
///
/// # Safety
/// `s` is a live string cell.
pub unsafe fn utf8(s: *const u8) -> Vec<u8> {
    usv(unsafe { wtf8(s) })
}

/// WTF-8 made UTF-8: each surrogate's three bytes (`ED A0..BF xx`)
/// become those of U+FFFD.
pub fn usv(mut spelled: Vec<u8>) -> Vec<u8> {
    let mut at = 0;
    while at + 2 < spelled.len() {
        if spelled[at] == 0xED && spelled[at + 1] >= 0xA0 {
            spelled[at..at + 3].copy_from_slice(&[0xEF, 0xBF, 0xBD]);
            at += 3;
        } else {
            at += 1;
        }
    }
    spelled
}

/// A string's code units, each cut to its low byte.
///
/// # Safety
/// `s` is a live string cell.
pub unsafe fn latin1(s: *const u8) -> Vec<u8> {
    latin1_of_wtf8(&unsafe { wtf8(s) })
}

/// The code points of a WTF-8 spelling, each cut to its low byte.
pub fn latin1_of_wtf8(spelled: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(spelled.len());
    let mut at = 0;
    while let Some(&lead) = spelled.get(at) {
        // the code point's length from its lead byte; WTF-8 is well formed
        let (len, mut cp) = match lead {
            0x00..=0x7F => (1, lead as u32),
            0xC0..=0xDF => (2, (lead & 0x1F) as u32),
            0xE0..=0xEF => (3, (lead & 0x0F) as u32),
            _ => (4, (lead & 0x07) as u32),
        };
        for &b in spelled.iter().skip(at + 1).take(len - 1) {
            cp = (cp << 6) | (b & 0x3F) as u32;
        }
        out.push(cp as u8);
        at += len;
    }
    out
}

/// An owned Latin-1 string of `bytes`.
///
/// # Safety
/// The string runtime must be usable.
pub unsafe fn latin1_str(bytes: &[u8]) -> *mut u8 {
    let s = unsafe { __torajs_str_alloc_pooled_enc(bytes.len() as u64, 1) };
    let dst = unsafe { s.add(STR_HDR_SIZE) };
    unsafe { core::ptr::copy_nonoverlapping(bytes.as_ptr(), dst, bytes.len()) };
    s
}

/// An owned array of owned Latin-1 strings.
///
/// # Safety
/// The string and array runtimes must be usable.
pub unsafe fn str_array(items: &[Vec<u8>]) -> *mut u8 {
    let mut arr = unsafe { __torajs_arr_alloc(items.len().max(1) as u64) };
    for item in items {
        arr = unsafe { __torajs_arr_push(arr, latin1_str(item) as i64) };
    }
    arr
}

/// The pairs of a packed field list: every name and value ended by a
/// NUL, which no field can hold.
pub fn pairs(packed: &[u8]) -> Vec<(&[u8], &[u8])> {
    let mut items = packed.split(|&b| b == 0);
    let mut out = Vec::new();
    while let (Some(name), Some(value)) = (items.next(), items.next()) {
        out.push((name, value));
    }
    out
}

/// `127.0.0.1`, `0.0.0.0` or `localhost`: the IPv4 address a host names
/// without a lookup. An empty host is every address.
pub fn ipv4(host: &[u8]) -> Option<[u8; 4]> {
    if host.is_empty() {
        return Some([0; 4]);
    }
    if host == b"localhost" {
        return Some([127, 0, 0, 1]);
    }
    let mut out = [0u8; 4];
    let mut parts = host.split(|&b| b == b'.');
    for slot in &mut out {
        let part = parts.next()?;
        if part.is_empty() || part.len() > 3 || !part.iter().all(u8::is_ascii_digit) {
            return None;
        }
        let n = part.iter().fold(0u32, |n, d| n * 10 + u32::from(d - b'0'));
        *slot = u8::try_from(n).ok()?;
    }
    parts.next().is_none().then_some(out)
}
