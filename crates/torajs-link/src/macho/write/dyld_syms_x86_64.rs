//! The libSystem exports only the x86-64 runtime archives name: the
//! legacy-ABI variants (`$INODE64`, the 64-bit-inode `stat` family;
//! `$NOCANCEL`, the non-cancellation-point syscalls) that x86-64 macOS
//! keeps beside the plain names arm64 has, and the helpers std reaches
//! for there and not on arm64. An arm64 member names none of them.

use std::collections::BTreeSet;
use std::sync::OnceLock;

pub(super) const LIBSYSTEM_X86_64_SYMS: &[&str] = &[
    "___bzero",
    "_clock_gettime_nsec_np",
    "_close$NOCANCEL",
    "_fstat$INODE64",
];

/// The libSystem names an x86-64 link binds: arm64's and the ones
/// above.
pub(crate) fn libsystem_set_x86_64() -> &'static BTreeSet<&'static str> {
    static SET: OnceLock<BTreeSet<&'static str>> = OnceLock::new();
    let (all, x86) = (super::dyld_syms::LIBSYSTEM_SYMS, LIBSYSTEM_X86_64_SYMS);
    SET.get_or_init(|| all.iter().chain(x86).copied().collect())
}
