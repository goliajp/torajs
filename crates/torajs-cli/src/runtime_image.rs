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

/// Forwards the default archives' env names, then `"--"`, then the
/// optional archives' to `runtime_overlay_image!`, so the default list
/// comes from the same macro as [`TORAJS_RUNTIME_IMAGE`]'s.
#[cfg(target_vendor = "apple")]
macro_rules! overlay_of_optional {
    ($($default:literal),* $(,)?) => {
        torajs_runtime_image::runtime_optional_staticlib_envs!(
            torajs_rtlinked_macro::runtime_overlay_image,
            $($default,)*
            "--"
        )
    };
}

/// The overlays of the host's runtime image, each holding optional
/// runtime libraries a link reaches only when the program references
/// them (the full set last): one, of every optional library, read back
/// against [`TORAJS_RUNTIME_IMAGE`]. Only a Mach-O runtime has one.
#[cfg(target_vendor = "apple")]
pub static TORAJS_RUNTIME_OVERLAYS: &[&[u8]] = &[torajs_runtime_image::runtime_staticlib_envs!(
    overlay_of_optional
)];

/// No overlay outside Mach-O hosts.
#[cfg(not(target_vendor = "apple"))]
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

#[cfg(all(test, target_vendor = "apple"))]
mod tests {
    use super::{TORAJS_RUNTIME_IMAGE, TORAJS_RUNTIME_OVERLAYS};
    use torajs_link::archives_merge_overlay::merge_overlay;
    use torajs_rtimage::image::{Image, parse_overlay};

    const KERNELS: [&str; 3] = [
        "___torajs_flate_init",
        "___torajs_flate_deflate",
        "___torajs_flate_inflate",
    ];

    // an overlay built over another default image would read wrong
    // bytes with no error, so every default archive's bodies must come
    // back unchanged through the merged view
    #[test]
    fn the_overlay_reads_back_over_the_embedded_default_image() {
        let default = Image::parse(TORAJS_RUNTIME_IMAGE).unwrap();
        let merged = merge_overlay(TORAJS_RUNTIME_IMAGE, TORAJS_RUNTIME_OVERLAYS[0]).unwrap();
        let n_default = default.archive_count();
        assert!(merged.archive_count() > n_default);
        for a in 0..n_default {
            let want: Vec<_> = default.members(a).map(|m| (m.name, m.data)).collect();
            let got: Vec<_> = merged.members(a).map(|m| (m.name, m.data)).collect();
            assert_eq!(got, want, "archive {a}");
        }
    }

    #[test]
    fn the_kernels_are_in_the_overlay_index_only() {
        let default = Image::parse(TORAJS_RUNTIME_IMAGE).unwrap();
        let overlay = parse_overlay(TORAJS_RUNTIME_OVERLAYS[0]).unwrap().index();
        for name in KERNELS {
            assert!(
                overlay.find_symbol(name).is_some(),
                "{name} not in the overlay"
            );
            assert!(
                default.find_symbol(name).is_none(),
                "{name} in the default image"
            );
        }
    }

    // a missing name is reported as an optional library's feature by its
    // prefix alone, so each optional archive's `___torajs_` names must
    // carry its own row's prefix and no default archive's may carry any
    #[test]
    fn each_optional_archive_owns_the_names_with_its_prefix() {
        use torajs_runtime_image::OPTIONAL_FEATURES;
        let n_default = Image::parse(TORAJS_RUNTIME_IMAGE).unwrap().archive_count();
        let whole = parse_overlay(TORAJS_RUNTIME_OVERLAYS[0]).unwrap().index();
        assert_eq!(whole.archive_count(), n_default + OPTIONAL_FEATURES.len());
        let prefixed = |name: &str, prefix: &str| {
            name.strip_prefix('_')
                .is_some_and(|c| c.starts_with(prefix))
        };
        for sym in whole.symbols() {
            if let Some(row) = sym.archive_idx.checked_sub(n_default) {
                if sym.name.starts_with("___torajs_") {
                    let prefix = OPTIONAL_FEATURES[row].0;
                    assert!(prefixed(sym.name, prefix), "{} not {prefix}", sym.name);
                }
            } else {
                let hit = OPTIONAL_FEATURES
                    .iter()
                    .find(|(p, _)| prefixed(sym.name, p));
                assert!(
                    hit.is_none(),
                    "{} of a default archive is {hit:?}",
                    sym.name
                );
            }
        }
        let flate = OPTIONAL_FEATURES
            .iter()
            .position(|(p, _)| *p == "__torajs_flate_")
            .expect("a flate row");
        for name in KERNELS {
            let sym = (whole.symbols()).find(|s| s.name == name).unwrap();
            assert_eq!(sym.archive_idx, n_default + flate, "{name}");
        }
    }
}
