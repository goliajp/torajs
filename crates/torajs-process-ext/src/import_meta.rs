//! The kernels behind a module's `import.meta` paths: the path and the
//! directory of a module of a built executable, which sits where the
//! module sat relative to the entry, the entry's directory taken to be
//! the executable's; and the `file:` URL of a module's path.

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

/// The WTF-8 spelling of the string cell `s`.
///
/// # Safety
/// `s` is a live string cell.
unsafe fn spelled(s: *const u8) -> Vec<u8> {
    let len = unsafe { __torajs_str_wtf8_into(s, core::ptr::null_mut(), 0) };
    let mut out = vec![0u8; len as usize];
    unsafe { __torajs_str_wtf8_into(s, out.as_mut_ptr(), len) };
    out
}

/// The path of the module `up` directories above the entry's and then
/// down `rel`, the entry's directory being the running executable's,
/// as a fresh Str.
///
/// # Safety
/// `rel` is a live string cell; the string runtime must be usable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_import_meta_path(up: f64, rel: *const u8) -> *mut u8 {
    let path = unsafe { beside_executable(up, rel) };
    unsafe { alloc_str(&path) }
}

/// The directory of the module `__torajs_import_meta_path` places, as a
/// fresh Str: its path up to the last `/`, or `/` when nothing is left.
///
/// # Safety
/// `rel` is a live string cell; the string runtime must be usable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_import_meta_dir(up: f64, rel: *const u8) -> *mut u8 {
    let path = unsafe { beside_executable(up, rel) };
    unsafe { alloc_str(module_dir(&path)) }
}

/// [`module_path`] against the running executable's canonical path.
///
/// # Safety
/// `rel` is a live string cell.
unsafe fn beside_executable(up: f64, rel: *const u8) -> Vec<u8> {
    let rel = unsafe { spelled(rel) };
    let mut exe = [0u8; 4096];
    let n = torajs_syscall::self_exe_realpath(&mut exe).unwrap_or(0);
    module_path(&exe[..n], up as usize, &rel)
}

/// The `file:` URL of the absolute path `path` as a fresh Str.
///
/// # Safety
/// `path` is a live string cell; the string runtime must be usable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_import_meta_url(path: *const u8) -> *mut u8 {
    let path = unsafe { spelled(path) };
    unsafe { alloc_str(&file_url(&path)) }
}

/// The directory of the executable at `exe`, less its last `up`
/// components (none are left past the root), joined with `rel`. An
/// empty `exe`, from a host that did not answer, reads as the root.
fn module_path(exe: &[u8], up: usize, rel: &[u8]) -> Vec<u8> {
    // a directory is spelled without its trailing `/`: the root is empty
    let mut dir = parent(exe);
    for _ in 0..up {
        dir = parent(dir);
    }
    let mut path = Vec::with_capacity(dir.len() + 1 + rel.len());
    path.extend_from_slice(dir);
    path.push(b'/');
    path.extend_from_slice(rel);
    path
}

/// The directory of the absolute module path `path`: up to its last
/// `/`, which no file name holds, or `/` when that leaves nothing.
fn module_dir(path: &[u8]) -> &[u8] {
    match parent(path) {
        [] => b"/",
        dir => dir,
    }
}

/// `path` up to its last `/`; empty when there is none.
fn parent(path: &[u8]) -> &[u8] {
    let end = path.iter().rposition(|&b| b == b'/').unwrap_or(0);
    &path[..end]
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
    use super::{file_url, module_dir, module_path};

    #[test]
    fn a_file_url_encodes_the_url_path_set() {
        assert_eq!(
            file_url("/a b/c#%.ts".as_bytes()),
            b"file:///a%20b/c%23%25.ts"
        );
        assert_eq!(file_url("/é".as_bytes()), b"file:///%C3%A9");
        assert_eq!(file_url("/[x]^|".as_bytes()), b"file:///[x]^|");
    }

    fn path(exe: &str, up: usize, rel: &str) -> String {
        String::from_utf8(module_path(exe.as_bytes(), up, rel.as_bytes())).unwrap()
    }

    #[test]
    fn a_module_sits_beside_the_executable_as_beside_the_entry() {
        assert_eq!(
            path("/opt/app/bin/app", 0, "main.ts"),
            "/opt/app/bin/main.ts"
        );
        assert_eq!(
            path("/opt/app/bin/app", 0, "lib/a.ts"),
            "/opt/app/bin/lib/a.ts"
        );
        assert_eq!(
            path("/opt/app/bin/app", 1, "shared/x.ts"),
            "/opt/app/shared/x.ts"
        );
        assert_eq!(
            path("/opt/app/bin/app", 0, "[stdin]"),
            "/opt/app/bin/[stdin]"
        );
        assert_eq!(
            path("/opt/app/bin/app", 0, "sub/é.ts"),
            "/opt/app/bin/sub/é.ts"
        );
    }

    #[test]
    fn going_up_stops_at_the_root() {
        assert_eq!(path("/opt/app/bin/app", 3, "x.ts"), "/x.ts");
        assert_eq!(path("/opt/app/bin/app", 9, "x.ts"), "/x.ts");
        assert_eq!(path("/app", 0, "main.ts"), "/main.ts");
        assert_eq!(path("/app", 2, "a/b.ts"), "/a/b.ts");
    }

    #[test]
    fn a_module_s_directory_is_its_path_up_to_the_last_slash() {
        let dir = |p: &str| String::from_utf8(module_dir(p.as_bytes()).to_vec()).unwrap();
        assert_eq!(dir("/opt/app/bin/main.ts"), "/opt/app/bin");
        assert_eq!(dir("/opt/app/bin/sub/é.ts"), "/opt/app/bin/sub");
        assert_eq!(dir("/x.ts"), "/");
        assert_eq!(dir("/[stdin]"), "/");
    }

    #[test]
    fn an_unknown_executable_reads_as_the_root() {
        assert_eq!(path("", 0, "main.ts"), "/main.ts");
        assert_eq!(path("", 1, "x.ts"), "/x.ts");
    }
}
