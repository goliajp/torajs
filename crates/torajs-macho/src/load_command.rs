//! Load-command tags and the fixed sizes of the load commands whose
//! size does not depend on a payload, per `<mach-o/loader.h>`.

/// `LC_REQ_DYLD` — flag bit signalling that dyld must understand
/// this load command type or refuse to load the image.
pub const LC_REQ_DYLD: u32 = 0x8000_0000;
/// `LC_LOAD_DYLIB` — bind a dynamic library at exec time.
pub const LC_LOAD_DYLIB: u32 = 0xC;
/// `LC_LOAD_DYLINKER` — points at `/usr/lib/dyld`.
pub const LC_LOAD_DYLINKER: u32 = 0xE;
/// `LC_DYSYMTAB` — symbol partition (local / extdef / undef).
pub const LC_DYSYMTAB: u32 = 0xB;
/// `LC_BUILD_VERSION` — platform + min OS + SDK.
pub const LC_BUILD_VERSION: u32 = 0x32;
/// `LC_MAIN` — entry point file offset.
pub const LC_MAIN: u32 = LC_REQ_DYLD | 0x28;

/// `PLATFORM_MACOS` — the platform tag for macOS in
/// `build_version_command.platform`.
pub const PLATFORM_MACOS: u32 = 1;

/// `LC_MAIN` = 24 bytes (entry_off u64 + stacksize u64).
pub const MAIN_CMDSIZE: u32 = 24;

/// `LC_DYSYMTAB` = 80 bytes fixed.
pub const DYSYMTAB_CMDSIZE: u32 = 80;

/// `LC_CODE_SIGNATURE` — `linkedit_data_command` pointing into
/// `__LINKEDIT` at the embedded codesign blob.
pub const LC_CODE_SIGNATURE: u32 = 0x1D;

/// `LC_DYLD_CHAINED_FIXUPS` — `linkedit_data_command` pointing
/// at the dyld chained-fixups blob in `__LINKEDIT`. Modern
/// macOS (≥ 12 on arm64) requires this LC for dyld to bind any
/// `__DATA,__la_symbol_ptr` slot referencing an LC_LOAD_DYLIB
/// import. Value carries the `LC_REQ_DYLD` flag so older dyld
/// implementations refuse the binary rather than silent-skip.
pub const LC_DYLD_CHAINED_FIXUPS: u32 = LC_REQ_DYLD | 0x34;

/// `LC_SEGMENT_SPLIT_INFO` — `linkedit_data_command` naming the
/// split-segment info.
pub const LC_SEGMENT_SPLIT_INFO: u32 = 0x1E;

/// `LC_FUNCTION_STARTS` — `linkedit_data_command` naming the
/// compressed table of function start addresses.
pub const LC_FUNCTION_STARTS: u32 = 0x26;

/// `LC_DATA_IN_CODE` — `linkedit_data_command` naming the table of
/// data ranges inside code sections.
pub const LC_DATA_IN_CODE: u32 = 0x29;

/// `LC_DYLIB_CODE_SIGN_DRS` — `linkedit_data_command` naming the
/// code-signing designated requirements copied from linked dylibs.
pub const LC_DYLIB_CODE_SIGN_DRS: u32 = 0x2B;

/// `LC_LINKER_OPTIMIZATION_HINT` — `linkedit_data_command` naming the
/// linker optimization hints of an object file.
pub const LC_LINKER_OPTIMIZATION_HINT: u32 = 0x2E;

/// `LC_DYLD_EXPORTS_TRIE` — `linkedit_data_command` naming the
/// exports trie.
pub const LC_DYLD_EXPORTS_TRIE: u32 = LC_REQ_DYLD | 0x33;

/// `linkedit_data_command` total size = 16 bytes (cmd + cmdsize +
/// dataoff + datasize).
pub const LINKEDIT_DATA_CMDSIZE: u32 = 16;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn values_match_apple_loader_h() {
        assert_eq!(LC_REQ_DYLD, 0x8000_0000);
        assert_eq!(LC_LOAD_DYLIB, 0xC);
        assert_eq!(LC_LOAD_DYLINKER, 0xE);
        assert_eq!(LC_DYSYMTAB, 0xB);
        assert_eq!(LC_BUILD_VERSION, 0x32);
        assert_eq!(LC_MAIN, 0x8000_0028);
        assert_eq!(LC_CODE_SIGNATURE, 0x1D);
        assert_eq!(LC_DYLD_CHAINED_FIXUPS, 0x8000_0034);
        assert_eq!(PLATFORM_MACOS, 1);
        assert_eq!(MAIN_CMDSIZE, 24);
        assert_eq!(DYSYMTAB_CMDSIZE, 80);
        assert_eq!(LINKEDIT_DATA_CMDSIZE, 16);
    }
}
