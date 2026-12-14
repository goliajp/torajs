//! A name an optional runtime library would define, missing from a link
//! for a target with no copy of that library, is reported as the
//! library's feature; every other failure prints as it always has.

use crate::link_error::{UnresolvedNames, judge};
use crate::test_probe_archive::overlay_defining;
use torajs_link::ArchiveLayoutError;
use torajs_link::coff::link::PeLinkError;
use torajs_link::elf::link::ElfLinkError;

const FLATE: &str = "error: CompressionStream / DecompressionStream is not implemented for target `x86_64-unknown-linux-musl` yet";
const SAB: &str =
    "error: SharedArrayBuffer is not implemented for target `x86_64-unknown-linux-musl` yet";
const TRIPLE: &str = "x86_64-unknown-linux-musl";

fn names(n: &[&str]) -> Vec<String> {
    n.iter().map(|s| s.to_string()).collect()
}

fn as_is<E: UnresolvedNames>(err: &E) -> (Vec<String>, u8) {
    (vec![format!("link error: {err:?}")], 1)
}

#[test]
fn names_of_one_optional_library_are_its_feature() {
    let err = ElfLinkError::Unresolved(names(&["__torajs_flate_inflate", "__torajs_flate_init"]));
    assert_eq!(judge(TRIPLE, "", &[], &err), (names(&[FLATE]), 2));
}

#[test]
fn two_features_print_in_table_order() {
    let err = PeLinkError::Unresolved(names(&["__torajs_sab_new", "__torajs_flate_init"]));
    assert_eq!(judge(TRIPLE, "", &[], &err), (names(&[FLATE, SAB]), 2));
}

#[test]
fn names_of_no_optional_library_print_as_they_are() {
    let err = ElfLinkError::Unresolved(names(&["__torajs_defined_nowhere", "memcpy"]));
    assert_eq!(judge(TRIPLE, "", &[], &err), as_is(&err));
    // a Mach-O name is spelled with its underscore: without it, no match
    let err = ArchiveLayoutError::unresolved(names(&["__torajs_flate_init"]));
    assert_eq!(judge(TRIPLE, "_", &[], &err), as_is(&err));
}

#[test]
fn other_names_follow_the_feature_on_a_link_error_line() {
    let err = ArchiveLayoutError::unresolved(names(&["___torajs_flate_init", "_elsewhere"]));
    let rest = ArchiveLayoutError::unresolved(names(&["_elsewhere"]));
    let want = vec![FLATE.to_string(), format!("link error: {rest:?}")];
    assert_eq!(judge(TRIPLE, "_", &[], &err), (want, 1));
}

#[test]
fn a_failure_other_than_unresolved_names_prints_as_it_is() {
    let err = PeLinkError::OrdinalImport {
        symbol: "__torajs_flate_init".into(),
    };
    assert_eq!(judge(TRIPLE, "", &[], &err), as_is(&err));
}

#[test]
fn a_name_an_overlay_of_the_target_defines_is_no_missing_feature() {
    let overlay = overlay_defining("___torajs_flate_init");
    let overlays: [&[u8]; 1] = [&overlay];
    let err = ArchiveLayoutError::unresolved(names(&["___torajs_flate_init"]));
    assert_eq!(judge(TRIPLE, "_", &overlays, &err), as_is(&err));
    // one the overlay leaves out still is, and the defined one stays a
    // name on the link error line
    let err =
        ArchiveLayoutError::unresolved(names(&["___torajs_flate_inflate", "___torajs_flate_init"]));
    let rest = ArchiveLayoutError::unresolved(names(&["___torajs_flate_init"]));
    let want = vec![FLATE.to_string(), format!("link error: {rest:?}")];
    assert_eq!(judge(TRIPLE, "_", &overlays, &err), (want, 1));
}

/// A program using compression streams, lowered and linked for the host
/// as `tr build` does but against no overlay, misses the flate kernels
/// the way a target without the optional library does.
#[cfg(all(target_arch = "aarch64", target_vendor = "apple"))]
mod host {
    use super::{as_is, judge};
    use crate::cmd_build_lower::{Front, lower_to_ssa};
    use crate::cmd_build_world::World;
    use crate::runtime_image::{TORAJS_RUNTIME_IMAGE, TORAJS_RUNTIME_OVERLAYS};
    use torajs_codegen::isa::{Arm64, Isa};
    use torajs_link::format::{MachO, ObjectFormat};
    use torajs_target::{CapabilitySet, Target};
    use torajs_unit_build::back::link_config::link_config;

    #[test]
    fn a_real_mach_o_link_without_the_overlay_names_the_feature() {
        let path = format!(
            "{}/../../conformance/cases/ds-iface-001.ts",
            env!("CARGO_MANIFEST_DIR")
        );
        let target = Target::host().unwrap();
        let facts = crate::target_cpu::facts(Arm64::FACTS, target, None).unwrap();
        let conditions = crate::conditions_arg::with_defaults(target.profile(), &[]);
        let front = Front {
            target: Some(target.spec()),
            conditions: &conditions,
            jsx: crate::jsx_base::jsx_base(crate::jsx_base::Command::Build { production: false }),
            test_patterns: &Default::default(),
            error_unit: crate::builtin_units::error_for(target),
            paths_beside_executable: true,
            compiles_strings: false,
        };
        let mut module = lower_to_ssa(&path, &front, facts, None).expect("the case lowers");
        torajs_unit_build::back::prune::prune_unreachable(&mut module);
        let mut module = torajs_egraph::transform_module(module);
        torajs_unit_build::back::prune::prune_after_egraph(&mut module);
        let world = World::Archives {
            image: TORAJS_RUNTIME_IMAGE,
            dead_strip: true,
            deny: CapabilitySet::empty(),
        };
        let cfg = link_config::<MachO, Arm64, _>(MachO::ARM64, &module, &world, true);
        let err = MachO::link_for_exit_over(cfg, &[]).unwrap_err();
        let triple = target.triple();
        let line = format!(
            "error: CompressionStream / DecompressionStream is not implemented for target `{triple}` yet"
        );
        assert_eq!(
            judge(triple, MachO::SYMBOL_PREFIX, &[], &err),
            (vec![line], 2)
        );
        // the host's own overlay defines them: the error stays as it is
        assert_eq!(
            judge(triple, MachO::SYMBOL_PREFIX, TORAJS_RUNTIME_OVERLAYS, &err),
            as_is(&err)
        );
    }
}
