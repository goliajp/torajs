//! Whether the machine is quiet enough for a timing-budget assertion to
//! mean anything.
//!
//! A `tests/perf_gate.rs` budget compares wall-clock time against a fixed
//! number, so on a shared runner whose 1-minute load average is far above
//! its core count the comparison measures the other tenants, not the code.
//! Such a run is reported as "not measured" and passes; it is never retried
//! and the budgets themselves never change.
//!
//! load1 comes from `/proc/loadavg` on Linux and `sysctl -n vm.loadavg`
//! elsewhere (macOS). The crate stays std-only: no libc binding for
//! `getloadavg`, at the cost of one short-lived child process per check on
//! macOS.

use std::process::Command;

/// Default load1 at or above which timing budgets are not measured.
pub const PERF_GATE_LOAD_MAX: f64 = 14.0;

/// Overrides [`PERF_GATE_LOAD_MAX`]; meant for exercising the gate itself
/// (e.g. `0` makes every gate report "not measured").
pub const PERF_GATE_LOAD_MAX_ENV: &str = "TORAJS_PERF_GATE_LOAD_MAX";

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum LoadGate {
    Measure,
    NotMeasured { load1: f64, max: f64 },
}

impl LoadGate {
    /// `true` when the caller should run its timing assertion. Otherwise
    /// prints the one-line "not measured" record and returns `false`.
    pub fn should_measure(self) -> bool {
        match self {
            LoadGate::Measure => true,
            LoadGate::NotMeasured { load1, max } => {
                println!("perf_gate: not measured (load1={load1} >= {max})");
                false
            }
        }
    }
}

/// Reads load1 and the threshold and decides.
///
/// Panics when load1 cannot be read or the override does not parse: an
/// unreadable load must not silently turn into either verdict.
pub fn load_gate() -> LoadGate {
    decide(load1(), load_max())
}

fn decide(load1: f64, max: f64) -> LoadGate {
    if load1 >= max {
        LoadGate::NotMeasured { load1, max }
    } else {
        LoadGate::Measure
    }
}

fn load_max() -> f64 {
    match std::env::var(PERF_GATE_LOAD_MAX_ENV) {
        Ok(v) => v
            .trim()
            .parse()
            .unwrap_or_else(|_| panic!("{PERF_GATE_LOAD_MAX_ENV}={v:?} is not a number")),
        Err(std::env::VarError::NotPresent) => PERF_GATE_LOAD_MAX,
        Err(e) => panic!("{PERF_GATE_LOAD_MAX_ENV}: {e}"),
    }
}

fn load1() -> f64 {
    let text = if cfg!(target_os = "linux") {
        std::fs::read_to_string("/proc/loadavg").expect("read /proc/loadavg")
    } else {
        let out = Command::new("sysctl")
            .args(["-n", "vm.loadavg"])
            .output()
            .expect("spawn sysctl -n vm.loadavg");
        assert!(out.status.success(), "sysctl -n vm.loadavg: {}", out.status);
        String::from_utf8(out.stdout).expect("sysctl output is utf-8")
    };
    parse_load1(&text).unwrap_or_else(|| panic!("no load1 in {text:?}"))
}

/// First number in either `/proc/loadavg` (`"3.21 2.98 2.75 1/400 123"`)
/// or macOS `vm.loadavg` (`"{ 3.21 2.98 2.75 }"`).
fn parse_load1(text: &str) -> Option<f64> {
    text.split_whitespace()
        .find(|w| *w != "{")
        .and_then(|w| w.parse().ok())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_both_formats() {
        assert_eq!(parse_load1("3.21 2.98 2.75 1/400 123\n"), Some(3.21));
        assert_eq!(parse_load1("{ 14.50 2.98 2.75 }\n"), Some(14.5));
        assert_eq!(parse_load1("{ }"), None);
        assert_eq!(parse_load1(""), None);
    }

    #[test]
    fn threshold_is_inclusive() {
        assert_eq!(decide(13.99, 14.0), LoadGate::Measure);
        assert_eq!(
            decide(14.0, 14.0),
            LoadGate::NotMeasured {
                load1: 14.0,
                max: 14.0
            }
        );
        assert!(!decide(0.0, 0.0).should_measure());
    }

    #[test]
    fn reads_this_machine() {
        assert!(load1() >= 0.0);
    }
}
