//! The two kernels behind the built-in `os` module: one answers a
//! text fact about the host, the other a number. The module's source
//! names each fact by its index below; the host side is
//! `torajs_syscall::osinfo`. The environment is not read here: the
//! module's source reads `process.env` itself.
//!
//! An archive member of its own: every program links the
//! torajs-process member for its argv entry, so code living there
//! costs every build, and these kernels are reached only through the
//! module.

use torajs_process::os_str::alloc_str;
use torajs_syscall::osinfo::{self, Uname};

/// The text facts, by the index the module's source passes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Text {
    Uname(Uname),
    Arch,
    Platform,
    Cpus,
    UserName,
    UserShell,
    UserHomedir,
}

impl Text {
    fn from_index(i: i64) -> Option<Text> {
        Some(match i {
            0 => Text::Uname(Uname::Sysname),
            1 => Text::Uname(Uname::Release),
            2 => Text::Uname(Uname::Version),
            3 => Text::Uname(Uname::Machine),
            4 => Text::Uname(Uname::Nodename),
            5 => Text::Arch,
            6 => Text::Platform,
            7 => Text::Cpus,
            8 => Text::UserName,
            9 => Text::UserShell,
            10 => Text::UserHomedir,
            _ => return None,
        })
    }
}

/// The bytes of `fact` appended to `out`; nothing when the host does
/// not answer.
fn text(fact: Text, out: &mut Vec<u8>) {
    match fact {
        Text::Uname(field) => {
            let mut small = [0u8; 256];
            let n = osinfo::uname(field, &mut small).unwrap_or(0);
            out.extend_from_slice(&small[..n]);
        }
        Text::Arch => out.extend_from_slice(osinfo::ARCH.as_bytes()),
        Text::Platform => out.extend_from_slice(torajs_syscall::PLATFORM.as_bytes()),
        Text::Cpus => cpu_table(out),
        Text::UserName | Text::UserShell | Text::UserHomedir => user_field(fact, out),
    }
}

/// Every CPU on a line of its own, from one reading of the host:
/// speed, then the user, nice, sys, idle and irq milliseconds, then
/// the model, the fields split by tabs. The model is last, so a tab in
/// it splits nothing the reader needs. Empty when the host does not
/// list its CPUs.
fn cpu_table(out: &mut Vec<u8>) {
    let listed = osinfo::cpus(|cpu| {
        if !out.is_empty() {
            out.push(b'\n');
        }
        push_u64(out, cpu.speed_mhz.unwrap_or(0));
        for t in cpu.times_ms {
            out.push(b'\t');
            push_u64(out, t);
        }
        out.push(b'\t');
        // libuv's answer where the host names no model
        out.extend_from_slice(cpu.model.unwrap_or(b"unknown"));
    });
    if listed.is_none() {
        out.clear();
    }
}

/// `v` in decimal.
fn push_u64(out: &mut Vec<u8>, mut v: u64) {
    let mut digits = [0u8; 20];
    let mut at = digits.len();
    loop {
        at -= 1;
        digits[at] = b'0' + (v % 10) as u8;
        v /= 10;
        if v == 0 {
            break;
        }
    }
    out.extend_from_slice(&digits[at..]);
}

/// A field of the effective user's account entry.
fn user_field(fact: Text, out: &mut Vec<u8>) {
    let mut entry = [0u8; 4096];
    let (uid, _) = osinfo::effective_ids();
    let Some(pw) = osinfo::passwd(uid, &mut entry) else {
        return;
    };
    out.extend_from_slice(match fact {
        Text::UserName => pw.name,
        Text::UserShell => pw.shell,
        _ => pw.dir,
    });
}

/// Whether the effective user's account entry can be read.
fn has_account() -> bool {
    let mut entry = [0u8; 4096];
    osinfo::passwd(osinfo::effective_ids().0, &mut entry).is_some()
}

/// The number facts, by the index the module's source passes; a load
/// average takes a second index.
fn number(which: i64, i: u32) -> Option<f64> {
    match which {
        0 => osinfo::total_memory().map(|b| b as f64),
        1 => osinfo::free_memory().map(|b| b as f64),
        2 => osinfo::uptime_secs(),
        // libuv's `uv_available_parallelism` answers at least 1
        3 => Some(f64::from(
            osinfo::available_parallelism().unwrap_or(1).max(1),
        )),
        4 => osinfo::loadavg().and_then(|l| l.get(i as usize).copied()),
        5 => Some(osinfo::effective_ids().0 as f64),
        6 => Some(osinfo::effective_ids().1 as f64),
        // whether the effective user has an account entry: 1 or 0
        7 => Some(f64::from(u8::from(has_account()))),
        _ => None,
    }
}

/// The text fact `which` as a fresh Str; empty when the host does not
/// answer.
///
/// # Safety
/// The torajs-str pool must be usable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_os_text(which: f64) -> *mut u8 {
    let mut out = Vec::new();
    if let Some(fact) = Text::from_index(which as i64) {
        text(fact, &mut out);
    }
    unsafe { alloc_str(&out) }
}

/// The number fact `which` (of average `index`, for a load average);
/// 0 when the host does not answer.
#[unsafe(no_mangle)]
pub extern "C" fn __torajs_os_number(which: f64, index: f64) -> f64 {
    number(which as i64, index as u32).unwrap_or(0.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_text_index_names_a_fact() {
        for i in 0..=10 {
            assert!(Text::from_index(i).is_some(), "{i}");
        }
        assert_eq!(Text::from_index(11), None);
        assert_eq!(Text::from_index(-1), None);
    }

    #[test]
    fn host_numbers_are_plausible() {
        assert!(number(0, 0).unwrap() > number(1, 0).unwrap());
        assert!(number(3, 0).unwrap() >= 1.0);
        // `id -un` fails where the uid has no account entry
        let id_un = std::process::Command::new("id")
            .arg("-un")
            .output()
            .unwrap();
        assert_eq!(
            number(7, 0),
            Some(f64::from(u8::from(id_un.status.success())))
        );
        assert_eq!(number(8, 0), None);
    }

    #[test]
    fn the_cpu_table_has_a_line_per_cpu() {
        let mut out = Vec::new();
        text(Text::Cpus, &mut out);
        let table = String::from_utf8(out).unwrap();
        let lines: Vec<&str> = table.split('\n').collect();
        assert!(lines.len() as f64 >= number(3, 0).unwrap(), "{table}");
        for line in lines {
            let fields: Vec<&str> = line.splitn(7, '\t').collect();
            assert_eq!(fields.len(), 7, "{line}");
            assert!(
                fields[..6].iter().all(|f| f.parse::<u64>().is_ok()),
                "{line}"
            );
            let (user, idle): (u64, u64) = (fields[1].parse().unwrap(), fields[4].parse().unwrap());
            assert!(user + idle > 0, "{line}");
            assert!(!fields[6].is_empty(), "{line}");
        }
    }

    #[test]
    fn a_number_reads_in_decimal() {
        for v in [0, 7, 10, 1234567890, u64::MAX] {
            let mut out = Vec::new();
            push_u64(&mut out, v);
            assert_eq!(out, v.to_string().as_bytes());
        }
    }

    #[test]
    fn the_arch_and_platform_are_node_s_spellings() {
        let mut out = Vec::new();
        text(Text::Arch, &mut out);
        assert!(matches!(&out[..], b"arm64" | b"x64"));
        out.clear();
        text(Text::Platform, &mut out);
        assert!(matches!(&out[..], b"darwin" | b"linux"));
    }
}
