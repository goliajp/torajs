//! What macOS supplies to a loaded executable: the dynamic loader's
//! path and the system libraries an artifact binds against, with the
//! versions it asks for. Facts of the operating system, not of the
//! Mach-O format.

/// The dynamic loader every macOS executable names in
/// `LC_LOAD_DYLINKER`.
pub(crate) const DYLINKER_PATH: &str = "/usr/lib/dyld";

/// `libSystem.B.dylib` path — single dyld substrate for SD-1
/// (libcurl etc. deferred to SD-1+).
pub(crate) const LIBSYSTEM_PATH: &str = "/usr/lib/libSystem.B.dylib";

/// libSystem.B.dylib `current_version`, encoded as nibbles
/// `X.Y.Z = (X<<16)|(Y<<8)|Z`. `1356.0.0` matches macOS 14+
/// (verified via `otool -L` of an `ssa_inkwell`-built production
/// binary at HEAD `cd546fa`).
pub const LIBSYSTEM_CURRENT_VERSION: u32 = 1356u32 << 16;

/// libSystem.B.dylib `compatibility_version` = `1.0.0` — the
/// published stable contract dyld validates the binding against.
pub const LIBSYSTEM_COMPAT_VERSION: u32 = 1u32 << 16;

/// `libcurl.4.dylib` path — SD-4b second dyld substrate. Loaded
/// at the Apple-installed location; torajs-fetch's `_curl_easy_*`
/// imports resolve through dyld against the system curl.
pub(crate) const LIBCURL_PATH: &str = "/usr/lib/libcurl.4.dylib";

/// libcurl.4.dylib `current_version`. macOS 14+ ships
/// libcurl 8.x; we encode 8.0.0 as the conservative lower bound
/// (dyld treats the version as a minimum-acceptable hint).
pub const LIBCURL_CURRENT_VERSION: u32 = 8u32 << 16;

/// libcurl.4.dylib `compatibility_version` = `8.0.0`. dyld
/// enforces the runtime libcurl's `current_version` is `≥` this
/// value; using 8.0 means any 8.x ships.
pub const LIBCURL_COMPAT_VERSION: u32 = 8u32 << 16;
