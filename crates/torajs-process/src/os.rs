//! The two kernels behind the built-in `os` module: one answers a
//! text fact about the host, the other a number. The module's source
//! names each fact by its index below; the host side is
//! `torajs_syscall::osinfo`. The environment is not read here: the
//! module's source reads `process.env` itself.

use torajs_syscall::osinfo::{self, Uname};

use crate::os_str::alloc_str;

/// The text facts, by the index the module's source passes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Text {
    Uname(Uname),
    Arch,
    Platform,
    CpuModel,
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
            7 => Text::CpuModel,
            8 => Text::UserName,
            9 => Text::UserShell,
            10 => Text::UserHomedir,
            _ => return None,
        })
    }
}

/// Copy `bytes` into the front of `buf`, answering their length.
fn put(buf: &mut [u8; 4096], bytes: &[u8]) -> usize {
    let len = bytes.len().min(buf.len());
    buf[..len].copy_from_slice(&bytes[..len]);
    len
}

/// The bytes of `fact` written into `buf`, and their length; empty
/// when the host does not answer.
fn text(fact: Text, cpu: u32, buf: &mut [u8; 4096]) -> usize {
    let mut small = [0u8; 256];
    match fact {
        Text::Uname(field) => {
            let n = osinfo::uname(field, &mut small).unwrap_or(0);
            put(buf, &small[..n])
        }
        // libuv's answer where the host names no model
        Text::CpuModel => match osinfo::cpu_model(cpu, &mut small) {
            Some(n) => put(buf, &small[..n]),
            None => put(buf, b"unknown"),
        },
        Text::Arch => put(buf, osinfo::ARCH.as_bytes()),
        Text::Platform => put(buf, torajs_syscall::PLATFORM.as_bytes()),
        Text::UserName | Text::UserShell | Text::UserHomedir => user_field(fact, buf),
    }
}

/// A field of the effective user's account entry.
fn user_field(fact: Text, buf: &mut [u8; 4096]) -> usize {
    let mut entry = [0u8; 4096];
    let (uid, _) = osinfo::effective_ids();
    let Some(pw) = osinfo::passwd(uid, &mut entry) else {
        return 0;
    };
    let field = match fact {
        Text::UserName => pw.name,
        Text::UserShell => pw.shell,
        _ => pw.dir,
    };
    put(buf, field)
}

/// Whether the effective user's account entry can be read.
fn has_account() -> bool {
    let mut entry = [0u8; 4096];
    osinfo::passwd(osinfo::effective_ids().0, &mut entry).is_some()
}

/// The number facts, by the index the module's source passes; a CPU's
/// speed and times and a load average take a second index.
fn number(which: i64, i: u32) -> Option<f64> {
    let times = |field: usize| osinfo::cpu_times_ms(i).map(|t| t[field] as f64);
    match which {
        0 => osinfo::total_memory().map(|b| b as f64),
        1 => osinfo::free_memory().map(|b| b as f64),
        2 => osinfo::uptime_secs(),
        3 => osinfo::cpu_count().map(f64::from),
        4 => osinfo::cpu_speed_mhz(i).map(|m| m as f64),
        5..=9 => times(which as usize - 5),
        10 => osinfo::loadavg().and_then(|l| l.get(i as usize).copied()),
        11 => Some(osinfo::effective_ids().0 as f64),
        12 => Some(osinfo::effective_ids().1 as f64),
        // whether the effective user has an account entry: 1 or 0
        13 => Some(f64::from(u8::from(has_account()))),
        _ => None,
    }
}

/// The text fact `which` (of CPU `index`, for its model) as a fresh
/// Str; empty when the host does not answer.
///
/// # Safety
/// The torajs-str pool must be usable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_os_text(which: f64, index: f64) -> *mut u8 {
    let mut buf = [0u8; 4096];
    let len = Text::from_index(which as i64).map_or(0, |f| text(f, index as u32, &mut buf));
    unsafe { alloc_str(&buf[..len]) }
}

/// The number fact `which` (of CPU or average `index`, where it takes
/// one); 0 when the host does not answer.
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
        assert_eq!(number(13, 0), Some(1.0));
        assert_eq!(number(14, 0), None);
    }

    #[test]
    fn the_arch_and_platform_are_node_s_spellings() {
        let mut buf = [0u8; 4096];
        let n = text(Text::Arch, 0, &mut buf);
        assert!(matches!(&buf[..n], b"arm64" | b"x64"));
        let n = text(Text::Platform, 0, &mut buf);
        assert!(matches!(&buf[..n], b"darwin" | b"linux"));
    }
}
