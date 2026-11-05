//! The cores a build runs on, as the target facts codegen reads.

use std::process::ExitCode;

use torajs_core::ssa::TargetFacts;
use torajs_target::{Isa, Os, Target};

/// `base`, the instruction set's own facts, raised by what every core
/// of `isa` under `os` has: every Apple arm64 core has FEAT_JSCVT, while
/// a Linux arm64 build assumes the Armv8.0 baseline.
pub(crate) fn facts(base: TargetFacts, isa: Isa, os: Os) -> TargetFacts {
    TargetFacts {
        jscvt: isa == Isa::Aarch64 && os == Os::Darwin,
        ..base
    }
}

/// The facts of a build for the host's own target, `tr build`'s
/// default; on a host tr does not build for, the error printed and
/// exit code 2.
pub(crate) fn host(base: TargetFacts) -> Result<TargetFacts, ExitCode> {
    match Target::host() {
        Ok(t) => Ok(facts(base, t.isa(), t.os())),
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

    #[test]
    fn jscvt_on_apple_arm64_only() {
        let on = |triple| {
            let t = Target::parse(triple).unwrap();
            facts(Arm64::FACTS, t.isa(), t.os()).jscvt
        };
        assert!(on("aarch64-apple-darwin"));
        assert!(!on("aarch64-unknown-linux-musl"));
    }
}
