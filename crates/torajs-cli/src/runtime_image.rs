//! The runtime images `tr build` and `tr run` link against: every
//! runtime staticlib in link search order (`runtime_staticlib_envs!`
//! documents why that order), preprocessed when tr itself is compiled
//! and stripped to the atoms some program can reach.
//!
//! One image per target, each its own static: the host's from the
//! archives this tr was compiled with, an extra target's from the
//! archives `build.rs` publishes for it (`TORAJS_EXTRA_TARGETS`). `tr
//! run` only ever links the host's.

use torajs_link::target::{Format, Isa, Os, Target};

/// The host target's runtime image.
pub static TORAJS_RUNTIME_IMAGE: &[u8] =
    torajs_runtime_image::runtime_staticlib_envs!(torajs_rtlinked_macro::runtime_image);

/// The `aarch64-unknown-linux-musl` runtime image, in a tr built with
/// that extra target's archives.
#[cfg(torajs_runtime_aarch64_unknown_linux_musl)]
pub static TORAJS_RUNTIME_IMAGE_AARCH64_UNKNOWN_LINUX_MUSL: &[u8] = torajs_runtime_image::runtime_staticlib_envs!(
    target = "aarch64-unknown-linux-musl";
    torajs_rtlinked_macro::runtime_image
);

/// The `x86_64-unknown-linux-musl` runtime image, in a tr built with
/// that extra target's archives.
#[cfg(torajs_runtime_x86_64_unknown_linux_musl)]
pub static TORAJS_RUNTIME_IMAGE_X86_64_UNKNOWN_LINUX_MUSL: &[u8] = torajs_runtime_image::runtime_staticlib_envs!(
    target = "x86_64-unknown-linux-musl";
    torajs_rtlinked_macro::runtime_image
);

/// The runtime image an artifact for `target` links against; `None`
/// when this tr was built without that target's runtime. Resolved by
/// pattern on the target's variants, so it costs nothing at run time.
#[inline]
pub fn for_target(target: Target) -> Option<&'static [u8]> {
    match (target.isa, target.os, target.format) {
        #[cfg(all(target_arch = "aarch64", target_vendor = "apple"))]
        (Isa::Aarch64, Os::Darwin, Format::MachO) => Some(TORAJS_RUNTIME_IMAGE),
        #[cfg(not(all(target_arch = "aarch64", target_vendor = "apple")))]
        (Isa::Aarch64, Os::Darwin, Format::MachO) => None,
        #[cfg(torajs_runtime_aarch64_unknown_linux_musl)]
        (Isa::Aarch64, Os::Linux, Format::Elf64) => {
            Some(TORAJS_RUNTIME_IMAGE_AARCH64_UNKNOWN_LINUX_MUSL)
        }
        #[cfg(not(torajs_runtime_aarch64_unknown_linux_musl))]
        (Isa::Aarch64, Os::Linux, Format::Elf64) => None,
        (Isa::Aarch64, Os::Darwin, Format::Elf64) | (Isa::Aarch64, Os::Linux, Format::MachO) => {
            None
        }
        #[cfg(torajs_runtime_x86_64_unknown_linux_musl)]
        (Isa::X86_64, Os::Linux, Format::Elf64) => {
            Some(TORAJS_RUNTIME_IMAGE_X86_64_UNKNOWN_LINUX_MUSL)
        }
        (Isa::X86_64, _, _) => None,
    }
}
