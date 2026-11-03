//! `tr --print-targets` — every target triple tr knows of, one line
//! each: the triple, its dimensions, whether it is implemented, whether
//! this tr carries its runtime, and which one is the host.

use std::process::ExitCode;

use torajs_target::{Status, TABLE, Target, TargetSpec};

pub(crate) fn run() -> ExitCode {
    let host = Target::host().ok().map(Target::spec);
    println!(
        "{:<28} {:<8} {:<8} {:<5} {:<15} {:<13} {:<12} runtime",
        "triple", "isa", "os", "env", "format", "profile", "status"
    );
    for spec in TABLE {
        println!("{}", row(spec, has_runtime(spec), host == Some(spec)));
    }
    ExitCode::SUCCESS
}

fn has_runtime(spec: &'static TargetSpec) -> bool {
    Target::parse(spec.triple)
        .ok()
        .and_then(crate::runtime_image::for_target)
        .is_some()
}

fn row(spec: &TargetSpec, runtime: bool, host: bool) -> String {
    let lower = |d: &dyn std::fmt::Debug| format!("{d:?}").to_lowercase();
    let status = match spec.status {
        Status::Implemented => "implemented",
        Status::Planned => "planned",
    };
    let line = format!(
        "{:<28} {:<8} {:<8} {:<5} {:<15} {:<13} {:<12} {}",
        spec.triple,
        lower(&spec.isa),
        lower(&spec.os),
        lower(&spec.env),
        lower(&spec.format),
        spec.profile.name(),
        status,
        if runtime { "yes" } else { "no" },
    );
    if host { line + " (host)" } else { line }
}

#[cfg(test)]
mod tests {
    use super::row;
    use torajs_target::TABLE;

    #[test]
    fn a_row_names_every_dimension() {
        let darwin = TABLE
            .iter()
            .find(|s| s.triple == "aarch64-apple-darwin")
            .unwrap();
        assert_eq!(
            row(darwin, true, true)
                .split_whitespace()
                .collect::<Vec<_>>(),
            [
                "aarch64-apple-darwin",
                "aarch64",
                "darwin",
                "none",
                "macho",
                "native",
                "implemented",
                "yes",
                "(host)"
            ]
        );
        let wasm = TABLE
            .iter()
            .find(|s| s.triple == "wasm32-unknown-unknown")
            .unwrap();
        assert!(row(wasm, false, false).ends_with("freestanding  planned      no"));
    }
}
