//! The cores a build runs on, as the target facts codegen reads.

use std::process::ExitCode;

use torajs_core::ssa::TargetFacts;
use torajs_target::{Isa, Target};

/// The arm64 cores `--target-cpu` names, and whether each has
/// FEAT_JSCVT (Armv8.3, so every Armv8.3+ or Armv9 core).
const CPUS: &[(&str, bool)] = &[
    // Armv8.0, the baseline a Linux arm64 build assumes
    ("generic", false),
    // Armv8.2
    ("cortex-a55", false),
    ("cortex-a76", false),
    ("neoverse-n1", false),
    // Armv8.4 and Armv9.0
    ("neoverse-v1", true),
    ("neoverse-n2", true),
    ("neoverse-v2", true),
    ("apple-m1", true),
];

/// The names `--target-cpu` takes, comma-separated.
pub(crate) fn names() -> String {
    let names: Vec<&str> = CPUS.iter().map(|(n, _)| *n).collect();
    names.join(", ")
}

/// `base`, the instruction set's own facts, raised by what every core
/// `target` names has, or by what core `cpu` has when the build names
/// one: without a name, every Apple arm64 core has FEAT_JSCVT, while a
/// Linux arm64 build assumes the Armv8.0 baseline.
pub(crate) fn facts(
    base: TargetFacts,
    target: Target,
    cpu: Option<&str>,
) -> Result<TargetFacts, String> {
    let jscvt = match cpu {
        None => torajs_unit_build::unit::UnitTarget::every_core_has_jscvt(target),
        Some(_) if target.isa() != Isa::Aarch64 => {
            return Err("`--target-cpu` names an arm64 core".to_string());
        }
        Some(name) => match CPUS.iter().find(|(n, _)| *n == name) {
            Some(&(_, jscvt)) => jscvt,
            None => {
                let names = names();
                return Err(format!(
                    "unknown `--target-cpu` `{name}` (supported: {names})"
                ));
            }
        },
    };
    Ok(TargetFacts { jscvt, ..base })
}

/// The facts of a build for the host's own target, `tr build`'s
/// default; on a host tr does not build for, the error printed and
/// exit code 2.
pub(crate) fn host(base: TargetFacts) -> Result<TargetFacts, ExitCode> {
    match Target::host() {
        Ok(t) => Ok(facts(base, t, None).expect("no core named, so the target decides")),
        Err(e) => {
            eprintln!("error: {e}");
            Err(ExitCode::from(2))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use torajs_codegen::isa::{Arm64, Isa as _};

    fn jscvt(triple: &str, cpu: Option<&str>) -> Result<bool, String> {
        facts(Arm64::FACTS, Target::parse(triple).unwrap(), cpu).map(|f| f.jscvt)
    }

    #[test]
    fn jscvt_on_apple_arm64_only() {
        assert_eq!(jscvt("aarch64-apple-darwin", None), Ok(true));
        assert_eq!(jscvt("aarch64-unknown-linux-musl", None), Ok(false));
    }

    #[test]
    fn a_named_core_decides_either_way() {
        assert_eq!(jscvt("aarch64-apple-darwin", Some("generic")), Ok(false));
        let linux = "aarch64-unknown-linux-musl";
        assert_eq!(jscvt(linux, Some("neoverse-v1")), Ok(true));
        assert_eq!(jscvt(linux, Some("cortex-a76")), Ok(false));
        assert!(jscvt(linux, Some("pentium")).is_err());
    }

    #[test]
    fn the_other_facts_stay_the_instruction_sets() {
        let t = Target::parse("aarch64-unknown-linux-musl").unwrap();
        let f = facts(Arm64::FACTS, t, Some("apple-m1")).unwrap();
        assert_eq!(f.pin_scalars, Arm64::FACTS.pin_scalars);
        assert_eq!(f.fp_default_nan, Arm64::FACTS.fp_default_nan);
    }
}
