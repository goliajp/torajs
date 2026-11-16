//! The machine state an alternated run was taken in: the OS build, the
//! boot, the instrument's own source and how its processes are started.
//! A system update, a reboot or a change to this mode's code can move
//! the readings, so a caller comparing two results files checks these
//! first.

use std::process::Command;

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};

/// The text of the instrument: this mode's sources and the entropy
/// library it compiles.
const SOURCES: &[(&str, &str)] = &[
    ("instr_only.rs", include_str!("../instr_only.rs")),
    ("instr_only/alternate.rs", include_str!("alternate.rs")),
    ("instr_only/analysis.rs", include_str!("analysis.rs")),
    ("instr_only/args.rs", include_str!("args.rs")),
    ("instr_only/cell.rs", include_str!("cell.rs")),
    ("instr_only/launcher.rs", include_str!("launcher.rs")),
    ("instr_only/meta.rs", include_str!("meta.rs")),
    ("instr_only/pair_out.rs", include_str!("pair_out.rs")),
    ("instr_only/pair_row.rs", include_str!("pair_row.rs")),
    ("instr_only/pair_tests.rs", include_str!("pair_tests.rs")),
    ("instr_only/row.rs", include_str!("row.rs")),
    ("instr_only/spawn.rs", include_str!("spawn.rs")),
    ("instr_only/stage.rs", include_str!("stage.rs")),
    ("instr_only/tests.rs", include_str!("tests.rs")),
    (
        "native/fixed_entropy.c",
        include_str!("../../native/fixed_entropy.c"),
    ),
];

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub(crate) struct Meta {
    /// `kern.osversion`
    pub os_build: String,
    /// `kern.boottime`, seconds since the epoch
    pub boot_time: u64,
    /// SHA-256 over every file in `SOURCES`, name and text
    pub harness_src_sha256: String,
    /// how each runtime's processes were started
    pub env_note: String,
}

pub(crate) fn src_sha256() -> String {
    let mut all = Vec::new();
    for (name, text) in SOURCES {
        all.extend_from_slice(name.as_bytes());
        all.push(0);
        all.extend_from_slice(text.as_bytes());
        all.push(0);
    }
    crate::artifact_cache::sha256_hex(&all)
}

fn sysctl(name: &str) -> Result<String> {
    let out = Command::new("sysctl")
        .args(["-n", name])
        .output()
        .with_context(|| format!("spawning sysctl {name}"))?;
    anyhow::ensure!(out.status.success(), "sysctl {name}: {}", out.status);
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
}

/// The seconds of `{ sec = 1763190000, usec = 5 } Sat Nov 15 ...`.
pub(crate) fn parse_boottime(s: &str) -> Option<u64> {
    let rest = s.split_once("sec = ")?.1;
    let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
    digits.parse().ok()
}

pub(crate) fn probe(env_note: &str) -> Result<Meta> {
    let boot = sysctl("kern.boottime")?;
    Ok(Meta {
        os_build: sysctl("kern.osversion")?,
        boot_time: parse_boottime(&boot)
            .with_context(|| format!("kern.boottime `{boot}`: no seconds"))?,
        harness_src_sha256: src_sha256(),
        env_note: env_note.into(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sources_name_every_file_of_the_mode() {
        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/src/instr_only");
        let mut on_disk: Vec<String> = std::fs::read_dir(dir)
            .unwrap()
            .map(|e| format!("instr_only/{}", e.unwrap().file_name().to_string_lossy()))
            .collect();
        on_disk.push("instr_only.rs".into());
        on_disk.push("native/fixed_entropy.c".into());
        on_disk.sort();
        let mut listed: Vec<String> = SOURCES.iter().map(|(n, _)| n.to_string()).collect();
        listed.sort();
        assert_eq!(listed, on_disk);
    }

    #[test]
    fn boottime_reads_its_seconds() {
        let s = "{ sec = 1763190000, usec = 52 } Sat Nov 15 10:20:00 2026";
        assert_eq!(parse_boottime(s), Some(1_763_190_000));
        assert_eq!(parse_boottime("garbage"), None);
    }
}
