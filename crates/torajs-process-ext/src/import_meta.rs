//! The kernel behind a module's `import.meta.url`: the `file:` URL of
//! the module's path.

use torajs_process::os_str::alloc_str;

#[cfg(not(test))]
unsafe extern "C" {
    /// torajs-str: the WTF-8 spelling of any string cell into
    /// `buf[..cap]`, answering its full length.
    fn __torajs_str_wtf8_into(s: *const u8, buf: *mut u8, cap: u32) -> u32;
}

#[cfg(test)]
unsafe extern "C" fn __torajs_str_wtf8_into(_s: *const u8, _buf: *mut u8, _cap: u32) -> u32 {
    panic!("torajs-process-ext test stub: __torajs_str_wtf8_into");
}

/// The `file:` URL of the absolute path `path` as a fresh Str.
///
/// # Safety
/// `path` is a live string cell; the string runtime must be usable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_import_meta_url(path: *const u8) -> *mut u8 {
    let len = unsafe { __torajs_str_wtf8_into(path, core::ptr::null_mut(), 0) };
    let mut spelled = vec![0u8; len as usize];
    unsafe { __torajs_str_wtf8_into(path, spelled.as_mut_ptr(), len) };
    unsafe { alloc_str(&file_url(&spelled)) }
}

/// The `file:` URL of an absolute path, as Node's `pathToFileURL`
/// writes it: the path percent-encoded with the URL path set, plus `%`
/// and `\`. Every byte of the URL is ASCII.
fn file_url(path: &[u8]) -> Vec<u8> {
    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    let mut url = Vec::with_capacity(7 + path.len());
    url.extend_from_slice(b"file://");
    for &b in path {
        if b <= 0x20 || b >= 0x7f || b"\"#%<>?\\`{}".contains(&b) {
            url.extend_from_slice(&[b'%', HEX[usize::from(b >> 4)], HEX[usize::from(b & 15)]]);
        } else {
            url.push(b);
        }
    }
    url
}

#[cfg(test)]
mod tests {
    use super::file_url;

    #[test]
    fn a_file_url_encodes_the_url_path_set() {
        assert_eq!(
            file_url("/a b/c#%.ts".as_bytes()),
            b"file:///a%20b/c%23%25.ts"
        );
        assert_eq!(file_url("/é".as_bytes()), b"file:///%C3%A9");
        assert_eq!(file_url("/[x]^|".as_bytes()), b"file:///[x]^|");
    }
}
