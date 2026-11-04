//! The runtime image torajs-link's tests and examples link against.

/// Every runtime staticlib's `lib<name>.a` (as built in the active
/// profile) in link search order, preprocessed by
/// `torajs_rtimage::image::build_reachable` into the flat layout the
/// linker reads without parsing: only the members a program can pull,
/// the merged first-archive-wins symbol index sorted. tr embeds the
/// image torajs-cli builds from the same archives, further stripped to
/// the atoms a program can reach.
///
/// The proc macro runs inside this crate's compilation, which cargo
/// schedules after every runtime crate (each a dependency of
/// torajs-runtime-image) has written its archive, and registers every archive
/// in this crate's dep-info, so a runtime edit rebuilds the image.
pub static TORAJS_RUNTIME_IMAGE: &[u8] =
    torajs_runtime_image::runtime_staticlib_envs!(torajs_rtlinked_macro::runtime_reachable_image);
