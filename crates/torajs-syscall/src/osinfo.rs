//! What the host reports about itself: the kernel's name and release,
//! the machine and host names, the CPUs, memory, uptime, load and the
//! effective user's account entry. The per-OS halves sit in
//! `osinfo/darwin.rs` and `osinfo/linux.rs`; the runtime crates above
//! call these and name no OS themselves.
//!
//! An answer the host does not give is `None`; the caller decides what
//! stands in for it.

#[cfg(target_os = "macos")]
mod darwin;
#[cfg(target_os = "macos")]
use darwin as os;

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "linux")]
use linux as os;

#[cfg(target_os = "windows")]
mod windows;
#[cfg(target_os = "windows")]
use windows as os;

/// The instruction set the program was compiled for, in Node's
/// spelling (`process.arch`).
#[cfg(target_arch = "aarch64")]
pub const ARCH: &str = "arm64";
#[cfg(target_arch = "x86_64")]
pub const ARCH: &str = "x64";

/// One field of what `uname(2)` reports.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Uname {
    /// The kernel's name (`Darwin`, `Linux`).
    Sysname,
    /// The kernel's release (`25.0.0`, `6.8.0-45-generic`).
    Release,
    /// The kernel's build description.
    Version,
    /// The hardware name (`arm64`, `x86_64`).
    Machine,
    /// The host's name on the network (`gethostname(3)`).
    Nodename,
}

/// Write the `field` text into `buf` and answer its length.
#[inline]
pub fn uname(field: Uname, buf: &mut [u8; 256]) -> Option<usize> {
    os::uname(field, buf)
}

/// One logical CPU as the host reports it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Cpu<'a> {
    /// The model name; `None` where the host names none.
    pub model: Option<&'a [u8]>,
    /// The clock rate in MHz.
    pub speed_mhz: Option<u64>,
    /// The milliseconds spent in user, nice, system, idle and interrupt
    /// mode since boot.
    pub times_ms: [u64; 5],
}

/// Hand every logical CPU to `visit`, in order and from one reading of
/// the host's counters, and answer how many there were.
#[inline]
pub fn cpus(visit: impl FnMut(Cpu<'_>)) -> Option<u32> {
    os::cpus(visit)
}

/// How many CPUs this process may run on: the bits of its affinity
/// mask on Linux, the active CPUs on Darwin.
#[inline]
pub fn available_parallelism() -> Option<u32> {
    os::available_parallelism()
}

/// The bytes of physical memory.
#[inline]
pub fn total_memory() -> Option<u64> {
    os::total_memory()
}

/// The bytes of physical memory available to a new allocation.
#[inline]
pub fn free_memory() -> Option<u64> {
    os::free_memory()
}

/// The seconds since boot.
#[inline]
pub fn uptime_secs() -> Option<f64> {
    os::uptime_secs()
}

/// The 1, 5 and 15 minute load averages.
#[inline]
pub fn loadavg() -> Option<[f64; 3]> {
    os::loadavg()
}

/// The effective user and group ids.
#[inline]
pub fn effective_ids() -> (u32, u32) {
    os::effective_ids()
}

/// An account entry: the user's name, home directory and login shell,
/// each borrowed from the buffer [`passwd`] filled.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Passwd<'a> {
    pub name: &'a [u8],
    pub dir: &'a [u8],
    pub shell: &'a [u8],
}

/// The account entry of `uid`, read into `buf`.
#[inline]
pub fn passwd(uid: u32, buf: &mut [u8]) -> Option<Passwd<'_>> {
    os::passwd(uid, buf)
}

/// The field after `skip` colon-separated fields of a `passwd(5)` line.
#[cfg(any(target_os = "linux", test))]
#[inline]
fn passwd_field(line: &[u8], skip: usize) -> Option<&[u8]> {
    line.split(|&b| b == b':').nth(skip)
}

/// The entry of `uid` in a `passwd(5)` file's text: `name:password:
/// uid:gid:gecos:dir:shell`, one per line.
#[cfg(any(target_os = "linux", test))]
#[inline]
fn passwd_entry(text: &[u8], uid: u32) -> Option<Passwd<'_>> {
    (text.split(|&b| b == b'\n')).find_map(|line| {
        let id: u32 = core::str::from_utf8(passwd_field(line, 2)?)
            .ok()?
            .parse()
            .ok()?;
        if id != uid {
            return None;
        }
        Some(Passwd {
            name: passwd_field(line, 0)?,
            dir: passwd_field(line, 5)?,
            shell: passwd_field(line, 6)?,
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(field: Uname) -> String {
        let mut buf = [0u8; 256];
        let n = uname(field, &mut buf).expect("uname");
        String::from_utf8(buf[..n].to_vec()).unwrap()
    }

    fn sh(cmd: &str, args: &[&str]) -> String {
        let _children = crate::test_children::lock();
        let out = std::process::Command::new(cmd).args(args).output().unwrap();
        String::from_utf8(out.stdout)
            .unwrap()
            .trim_end()
            .to_string()
    }

    #[test]
    fn uname_matches_the_uname_command() {
        assert_eq!(text(Uname::Sysname), sh("uname", &["-s"]));
        assert_eq!(text(Uname::Release), sh("uname", &["-r"]));
        assert_eq!(text(Uname::Version), sh("uname", &["-v"]));
        assert_eq!(text(Uname::Machine), sh("uname", &["-m"]));
        assert_eq!(text(Uname::Nodename), sh("uname", &["-n"]));
    }

    #[test]
    fn cpus_have_a_model_and_times() {
        let mut seen = Vec::new();
        let n = cpus(|c| seen.push((c.model.map(<[u8]>::to_vec), c.times_ms))).expect("cpus");
        assert_eq!(n as usize, seen.len());
        let threads = std::thread::available_parallelism().unwrap().get() as u32;
        assert!(n >= threads, "{n} {threads}");
        // std also reads the cgroup quota on Linux, which may lower its count
        let p = available_parallelism().expect("parallelism");
        assert!(p >= threads && p <= n, "{p} {threads} {n}");
        #[cfg(target_os = "macos")]
        assert!(
            seen.iter()
                .all(|(m, _)| m.as_ref().is_some_and(|m| !m.is_empty()))
        );
        // every CPU has run or idled since boot
        assert!(seen.iter().all(|(_, t)| t[0] + t[3] > 0), "{seen:?}");
    }

    #[test]
    fn memory_and_uptime_are_plausible() {
        let total = total_memory().expect("total");
        let free = free_memory().expect("free");
        assert!(free > 0 && free < total, "{free} {total}");
        assert!(uptime_secs().expect("uptime") > 0.0);
        assert!(loadavg().expect("loadavg").iter().all(|l| *l >= 0.0));
    }

    #[test]
    fn the_effective_user_entry_agrees_with_id() {
        let (uid, gid) = effective_ids();
        assert_eq!(uid.to_string(), sh("id", &["-u"]));
        assert_eq!(gid.to_string(), sh("id", &["-g"]));
        let mut buf = [0u8; 4096];
        // `id -un` fails where the uid has no account entry
        let id_un = {
            let _children = crate::test_children::lock();
            std::process::Command::new("id")
                .arg("-un")
                .output()
                .unwrap()
        };
        match passwd(uid, &mut buf) {
            Some(pw) => {
                assert_eq!(std::str::from_utf8(pw.name).unwrap(), sh("id", &["-un"]));
                assert!(pw.dir.starts_with(b"/") && pw.shell.starts_with(b"/"));
            }
            None => assert!(!id_un.status.success()),
        }
    }

    #[test]
    fn a_passwd_line_splits_into_its_fields() {
        let text = b"root:x:0:0:root:/root:/bin/bash\nme:x:1000:1000:Me,,,:/home/me:/bin/zsh\n";
        let me = passwd_entry(text, 1000).unwrap();
        assert_eq!(
            (me.name, me.dir, me.shell),
            (&b"me"[..], &b"/home/me"[..], &b"/bin/zsh"[..])
        );
        assert_eq!(passwd_entry(text, 0).unwrap().name, b"root");
        assert_eq!(passwd_entry(text, 7), None);
    }
}
