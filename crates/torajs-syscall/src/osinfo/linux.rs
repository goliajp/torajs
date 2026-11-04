//! The Linux half of [`super`]: `uname(2)`, `clock_gettime(2)`, the
//! id syscalls, and the text files under `/proc`, `/sys` and `/etc`
//! that libuv reads for the same answers. The static target links no
//! libc, so the account entry is read from `/etc/passwd` itself.

use core::ffi::CStr;

use super::{Passwd, Uname};
use crate::arch::{syscall0, syscall1, syscall3};
use crate::sysno::*;

/// The whole of the file at `path`.
fn read_file(path: &CStr) -> Option<Vec<u8>> {
    let fd = unsafe { crate::open(path.as_ptr().cast(), O_RDONLY) }.ok()?;
    let mut out = Vec::new();
    let mut chunk = [0u8; 4096];
    let done = loop {
        match unsafe { crate::read(fd, &mut chunk) } {
            Ok(0) => break true,
            Ok(n) => out.extend_from_slice(&chunk[..n]),
            Err(_) => break false,
        }
    };
    let _ = crate::close(fd);
    done.then_some(out)
}

/// The text after `key` on the line that starts with it, blanks and
/// the colon trimmed.
fn value_of<'a>(text: &'a [u8], key: &[u8]) -> Option<&'a [u8]> {
    let line = (text.split(|&b| b == b'\n')).find(|l| l.starts_with(key))?;
    let rest = &line[key.len()..];
    let start = rest
        .iter()
        .position(|&b| !matches!(b, b' ' | b'\t' | b':'))?;
    Some(rest[start..].trim_ascii_end())
}

fn parse<T: core::str::FromStr>(bytes: &[u8]) -> Option<T> {
    core::str::from_utf8(bytes).ok()?.trim().parse().ok()
}

/// `struct utsname`: six 65-byte NUL-padded fields.
pub(super) fn uname(field: Uname, buf: &mut [u8; 256]) -> Option<usize> {
    let mut uts = [0u8; 6 * 65];
    if unsafe { syscall1(SYS_UNAME, uts.as_mut_ptr() as i64) } < 0 {
        return None;
    }
    let at = 65
        * match field {
            Uname::Sysname => 0,
            Uname::Nodename => 1,
            Uname::Release => 2,
            Uname::Version => 3,
            Uname::Machine => 4,
        };
    let raw = &uts[at..at + 65];
    let len = raw.iter().position(|&b| b == 0).unwrap_or(65);
    buf[..len].copy_from_slice(&raw[..len]);
    Some(len)
}

/// The `cpu<N>` lines of `/proc/stat`.
fn stat_cpu_lines(text: &[u8]) -> impl Iterator<Item = &[u8]> {
    (text.split(|&b| b == b'\n'))
        .filter(|l| l.starts_with(b"cpu") && l.get(3).is_some_and(u8::is_ascii_digit))
}

pub(super) fn cpu_count() -> Option<u32> {
    let text = read_file(c"/proc/stat")?;
    Some(stat_cpu_lines(&text).count() as u32)
}

/// The `model name` of the `cpu`th block of `/proc/cpuinfo`; arm64
/// kernels give none.
pub(super) fn cpu_model(cpu: u32, buf: &mut [u8; 256]) -> Option<usize> {
    let text = read_file(c"/proc/cpuinfo")?;
    let (mut block, mut in_block) = (0u32, false);
    for line in text.split(|&b| b == b'\n') {
        if line.is_empty() {
            block += in_block as u32;
            in_block = false;
            continue;
        }
        in_block = true;
        if block > cpu {
            break;
        }
        if block == cpu && line.starts_with(b"model name") {
            let model = value_of(line, b"model name")?;
            let len = model.len().min(buf.len());
            buf[..len].copy_from_slice(&model[..len]);
            return Some(len);
        }
    }
    None
}

/// `scaling_cur_freq`, in kHz.
pub(super) fn cpu_speed_mhz(cpu: u32) -> Option<u64> {
    let path = format!("/sys/devices/system/cpu/cpu{cpu}/cpufreq/scaling_cur_freq\0");
    let text = read_file(CStr::from_bytes_with_nul(path.as_bytes()).ok()?)?;
    parse::<u64>(&text).map(|khz| khz / 1000)
}

/// The `cpu<N>` line of `/proc/stat`: user, nice, system, idle, iowait,
/// irq, ... in clock ticks.
pub(super) fn cpu_times_ms(cpu: u32) -> Option<[u64; 5]> {
    let text = read_file(c"/proc/stat")?;
    let line = stat_cpu_lines(&text).nth(cpu as usize)?;
    let ticks: Vec<u64> = (line.split(|&b| b == b' '))
        .skip(1)
        .filter(|f| !f.is_empty())
        .map(parse)
        .collect::<Option<_>>()?;
    let ms = |i: usize| ticks.get(i).map(|t| t * 1000 / USER_HZ);
    Some([ms(0)?, ms(1)?, ms(2)?, ms(3)?, ms(5)?])
}

fn meminfo_bytes(key: &[u8]) -> Option<u64> {
    let text = read_file(c"/proc/meminfo")?;
    let value = value_of(&text, key)?;
    let kb = value.strip_suffix(b" kB").unwrap_or(value);
    parse::<u64>(kb).map(|kb| kb * 1024)
}

pub(super) fn total_memory() -> Option<u64> {
    meminfo_bytes(b"MemTotal:")
}

pub(super) fn free_memory() -> Option<u64> {
    meminfo_bytes(b"MemAvailable:")
}

/// `CLOCK_BOOTTIME`, which counts the time suspended too.
pub(super) fn uptime_secs() -> Option<f64> {
    let mut ts = [0i64; 2];
    let raw = unsafe {
        syscall3(
            SYS_CLOCK_GETTIME,
            CLOCK_BOOTTIME as i64,
            ts.as_mut_ptr() as i64,
            0,
        )
    };
    (raw >= 0).then(|| ts[0] as f64 + ts[1] as f64 / 1e9)
}

pub(super) fn loadavg() -> Option<[f64; 3]> {
    let text = read_file(c"/proc/loadavg")?;
    let mut fields = text.split(|&b| b == b' ').map(parse::<f64>);
    Some([fields.next()??, fields.next()??, fields.next()??])
}

pub(super) fn effective_ids() -> (u32, u32) {
    let uid = unsafe { syscall0(SYS_GETEUID) };
    let gid = unsafe { syscall0(SYS_GETEGID) };
    (uid as u32, gid as u32)
}

/// The entry is copied into `buf`: name, then directory, then shell.
pub(super) fn passwd(uid: u32, buf: &mut [u8]) -> Option<Passwd<'_>> {
    let text = read_file(c"/etc/passwd")?;
    let e = super::passwd_entry(&text, uid)?;
    let (n, d, s) = (e.name.len(), e.dir.len(), e.shell.len());
    if n + d + s > buf.len() {
        return None;
    }
    buf[..n].copy_from_slice(e.name);
    buf[n..n + d].copy_from_slice(e.dir);
    buf[n + d..n + d + s].copy_from_slice(e.shell);
    let (name, rest) = buf.split_at(n);
    let (dir, rest) = rest.split_at(d);
    Some(Passwd {
        name,
        dir,
        shell: &rest[..s],
    })
}
