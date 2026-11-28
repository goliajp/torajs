//! Which machine a results file was taken on, read on that machine by
//! the harness itself. Every "same machine?" question compares `id`
//! alone: the hostname is kept for people (`name`) and has had more
//! than one spelling on one machine. A value the system does not give
//! (any of them off macOS) is `null`, never guessed.

use std::process::Command;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Machine {
    /// first 12 hex digits of sha256(`IOPlatformUUID`)
    pub id: Option<String>,
    /// `hw.model`
    pub model: Option<String>,
    /// `machdep.cpu.brand_string`
    pub chip: Option<String>,
    /// `<hw.perflevelN.name>:<hw.perflevelN.physicalcpu>`, joined by
    /// `+`, level 0 first
    pub cores: Option<String>,
    /// `hw.memsize`
    pub mem_bytes: Option<u64>,
    /// `kern.osversion`
    pub os_build: Option<String>,
    pub boot: Boot,
    /// `hostname`; compared by nothing
    pub name: Option<String>,
}

/// `kern.bootsessionuuid` when the run started and when its results
/// were written: two different values say the machine restarted in
/// between.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Boot {
    pub start: Option<String>,
    pub end: Option<String>,
}

impl Machine {
    /// Reads this machine; `boot.end` stays empty until `end`.
    pub fn probe() -> Self {
        from_sources(ioreg().as_deref(), &sysctl, hostname())
    }

    /// Reads the boot session again, just before the results are written.
    pub fn end(&mut self) {
        self.boot.end = sysctl("kern.bootsessionuuid");
    }
}

fn from_sources(
    ioreg: Option<&str>,
    sysctl: &dyn Fn(&str) -> Option<String>,
    name: Option<String>,
) -> Machine {
    Machine {
        id: ioreg.and_then(platform_uuid).map(|u| id_of_uuid(&u)),
        model: sysctl("hw.model"),
        chip: sysctl("machdep.cpu.brand_string"),
        cores: cores(sysctl),
        mem_bytes: sysctl("hw.memsize").and_then(|v| v.parse().ok()),
        os_build: sysctl("kern.osversion"),
        boot: Boot {
            start: sysctl("kern.bootsessionuuid"),
            end: None,
        },
        name,
    }
}

/// The `IOPlatformUUID` value of `ioreg -rd1 -c IOPlatformExpertDevice`.
fn platform_uuid(ioreg: &str) -> Option<String> {
    ioreg.lines().find_map(|line| {
        let rest = line.trim().strip_prefix("\"IOPlatformUUID\"")?;
        let value = rest.trim_start().strip_prefix('=')?.trim();
        let value = value.strip_prefix('"')?.strip_suffix('"')?;
        (!value.is_empty()).then(|| value.to_string())
    })
}

pub(crate) fn id_of_uuid(uuid: &str) -> String {
    let mut hex = crate::artifact_cache::sha256_hex(uuid.as_bytes());
    hex.truncate(12);
    hex
}

/// `None` when any level's name or count is missing: a partial list
/// would read as a different machine.
fn cores(sysctl: &dyn Fn(&str) -> Option<String>) -> Option<String> {
    let n: usize = sysctl("hw.nperflevels")?.parse().ok()?;
    if n == 0 {
        return None;
    }
    let levels = (0..n)
        .map(|i| {
            let name = sysctl(&format!("hw.perflevel{i}.name"))?;
            let count: u32 = sysctl(&format!("hw.perflevel{i}.physicalcpu"))?
                .parse()
                .ok()?;
            Some(format!("{name}:{count}"))
        })
        .collect::<Option<Vec<_>>>()?;
    Some(levels.join("+"))
}

fn output(cmd: &str, args: &[&str]) -> Option<String> {
    let out = Command::new(cmd).args(args).output().ok()?;
    let text = String::from_utf8_lossy(&out.stdout).trim().to_string();
    (out.status.success() && !text.is_empty()).then_some(text)
}

fn ioreg() -> Option<String> {
    output("/usr/sbin/ioreg", &["-rd1", "-c", "IOPlatformExpertDevice"])
}

fn sysctl(key: &str) -> Option<String> {
    output("sysctl", &["-n", key])
}

pub(crate) fn hostname() -> Option<String> {
    output("hostname", &[])
}

/// sha256 of the file at `path`, `None` when it cannot be read.
pub(crate) fn file_sha256(path: &std::path::Path) -> Option<String> {
    let bytes = std::fs::read(path).ok()?;
    Some(crate::artifact_cache::sha256_hex(&bytes))
}

#[cfg(test)]
mod tests;
