//! The builtin units tr carries: compiled when tr itself is, by the
//! compiler tr is built from, against the runtime archives tr embeds.
//!
//! So far the injected `Error` hierarchy's unit for an arm64 macOS
//! host, which a program links under `TORAJS_BUILTIN_UNITS=error`.
//! A tr for another host carries none; a build for another target
//! links none either, and needs `TORAJS_UNIT_DIR` under that switch.

use torajs_target::Target;

#[cfg(all(target_arch = "aarch64", target_vendor = "apple"))]
const ERROR_UNIT: Option<&[u8]> = Some(torajs_runtime_image::runtime_staticlib_envs!(
    torajs_builtin_image::error_unit
));
#[cfg(not(all(target_arch = "aarch64", target_vendor = "apple")))]
const ERROR_UNIT: Option<&[u8]> = None;

// The unit's header names the sources of the hierarchy the macro's
// compiler was built from; this compiler links it only when its own
// are the same, so a tr whose two halves disagree does not compile.
const _: () = assert!(
    carried_is_current(ERROR_UNIT),
    "the carried `error` unit was compiled from other sources of the hierarchy than torajs-core"
);

const fn carried_is_current(unit: Option<&[u8]>) -> bool {
    let Some(unit) = unit else {
        return true;
    };
    let Some(hash) = torajs_unit_build::torajs_unit::header_source_hash(unit) else {
        return false;
    };
    let own = torajs_core::ast::unit_marks::stub::ERROR_UNIT_SOURCES;
    let mut i = 0;
    while i < own.len() {
        if hash[i] != own[i] {
            return false;
        }
        i += 1;
    }
    true
}

/// The `Error` hierarchy's unit tr carries for a build for `target`.
pub(crate) fn error_for(target: Target) -> Option<&'static [u8]> {
    static CARRIED: Option<&[u8]> = ERROR_UNIT;
    CARRIED.filter(|_| Target::host() == Ok(target))
}

/// [`error_for`] this machine, which `tr run` compiles for.
pub(crate) fn error_for_host() -> Option<&'static [u8]> {
    Target::host().ok().and_then(error_for)
}
