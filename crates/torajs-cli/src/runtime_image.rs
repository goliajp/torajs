//! The runtime images `tr build` and `tr run` link against: every
//! runtime staticlib in link search order (`runtime_staticlib_envs!`
//! documents why that order), preprocessed when tr itself is compiled
//! and stripped to the atoms some program can reach.
//!
//! One image per target, each its own static: the host's from the
//! archives this tr was compiled with, an extra target's from the
//! archives `build.rs` publishes for it (`TORAJS_EXTRA_TARGETS`), with
//! the statics generated from the target table. `tr run` only ever
//! links the host's.

use torajs_target::Target;

/// The host target's runtime image.
pub static TORAJS_RUNTIME_IMAGE: &[u8] =
    torajs_runtime_image::runtime_staticlib_envs!(torajs_rtlinked_macro::runtime_image);

/// The overlays of the host's runtime image, each holding optional
/// runtime libraries a link reaches only when the program references
/// them (the full set last); empty while no library is optional.
pub static TORAJS_RUNTIME_OVERLAYS: &[&[u8]] = &[];

include!(concat!(env!("OUT_DIR"), "/runtime_images.rs"));

/// The runtime image an artifact for `target` links against; `None`
/// when this tr was built without that target's runtime.
pub fn for_target(target: Target) -> Option<&'static [u8]> {
    if Target::host() == Ok(target) {
        return Some(TORAJS_RUNTIME_IMAGE);
    }
    EXTRA_IMAGES
        .iter()
        .find(|(triple, _)| *triple == target.triple())
        .map(|(_, image)| *image)
}

/// The overlays of [`for_target`]'s image: only the host's has any.
pub fn overlays_for(target: Target) -> &'static [&'static [u8]] {
    if Target::host() == Ok(target) {
        return TORAJS_RUNTIME_OVERLAYS;
    }
    &[]
}

/// The implemented triples this tr carries a runtime image for, comma
/// separated, for messages.
pub struct Backends;

impl std::fmt::Display for Backends {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let carried = torajs_target::implemented().filter(|t| for_target(*t).is_some());
        for (i, t) in carried.enumerate() {
            if i > 0 {
                f.write_str(", ")?;
            }
            f.write_str(t.triple())?;
        }
        Ok(())
    }
}
