//! The host time zone for Date's local-time path, with no libc.
//!
//! Replaces the libc `localtime_r` / `mktime` timezone lookup — the
//! last libc holdout on the Date local-time path — with a direct parse
//! of `/etc/localtime` via `torajs-syscall` open/read/close
//! ([`crate::tzif`]). The zone data yields exactly one primitive:
//! [`local_utoff`] — the UTC offset (seconds, DST included) effective
//! at a given instant. `tm.rs` combines it with the pure-Rust `civil`
//! calendar math, so no libc is touched anywhere on the path. Which
//! zone applies is `TZ`'s choice when it is set ([`crate::tz_env`]).

use crate::tz_env::{EnvZone, PosixTz, env_zone, id_after_zoneinfo};
use crate::tzif::{Tz, parse_tzif};

/// The effective zone: a parsed zone file, or a POSIX rule from `TZ`.
enum Zone {
    File(Tz),
    Rule(PosixTz),
}

// Plain statics (single-threaded runtime) cache the parsed zone; a
// `#[thread_local]` would drag `__tlv_bootstrap` into the binary.
static mut TZ_CACHE: Option<Zone> = None;
static mut TZ_TRIED: bool = false;

fn cached() -> Option<&'static Zone> {
    unsafe {
        if !(&raw const TZ_TRIED).read() {
            (&raw mut TZ_TRIED).write(true);
            let file = |path: &[u8]| read_file(path).and_then(|b| parse_tzif(&b)).map(Zone::File);
            let zone = match env_zone() {
                EnvZone::Unset => file(b"/etc/localtime\0"),
                EnvZone::File(_, path) => file(path),
                EnvZone::Rule(rule) => Some(Zone::Rule(rule)),
                EnvZone::Utc => None,
            };
            (&raw mut TZ_CACHE).write(zone);
        }
        (&raw const TZ_CACHE).as_ref()?.as_ref()
    }
}

/// Read a file fully via syscalls (no libc `fopen`). `path` is a
/// NUL-terminated byte string.
pub(crate) fn read_file(path: &[u8]) -> Option<Vec<u8>> {
    let fd =
        unsafe { torajs_syscall::open(path.as_ptr(), torajs_syscall::sysno::O_RDONLY) }.ok()?;
    let mut buf = Vec::new();
    let mut chunk = [0u8; 4096];
    loop {
        match unsafe { torajs_syscall::read(fd, &mut chunk) } {
            Ok(0) => break,
            Ok(n) => buf.extend_from_slice(&chunk[..n]),
            Err(_) => {
                let _ = torajs_syscall::close(fd);
                return None;
            }
        }
    }
    let _ = torajs_syscall::close(fd);
    Some(buf)
}

/// UTC offset in seconds (DST included) effective at `utc_secs`.
/// Degrades to 0 (UTC) if the zone file is missing or unparseable —
/// safe, never a panic.
pub fn local_utoff(utc_secs: i64) -> i32 {
    local_info(utc_secs).0
}

/// `(UTC offset seconds, is-DST)` effective at `utc_secs` — degrades
/// to `(0, false)` like [`local_utoff`].
pub fn local_info(utc_secs: i64) -> (i32, bool) {
    match cached() {
        Some(Zone::File(tz)) => tz.info_at(utc_secs),
        Some(Zone::Rule(rule)) => rule.info_at(utc_secs),
        None => (0, false),
    }
}

// IANA zone id ("Asia/Tokyo"), cached like TZ_CACHE.
static mut ZONE_ID: Option<&'static str> = None;
static mut ZONE_ID_TRIED: bool = false;

/// The effective IANA zone id: `TZ`'s zone file's, else the
/// `/etc/localtime` symlink target's (macOS points it at
/// `/var/db/timezone/zoneinfo/<id>`; Linux at `/usr/share/zoneinfo/<id>`).
/// `None` for a POSIX rule, or when the zone file path names no id.
pub fn zone_id() -> Option<&'static str> {
    unsafe {
        if !(&raw const ZONE_ID_TRIED).read() {
            (&raw mut ZONE_ID_TRIED).write(true);
            (&raw mut ZONE_ID).write(read_zone_id());
        }
        (&raw const ZONE_ID).read()
    }
}

fn read_zone_id() -> Option<&'static str> {
    // the same choice `cached` makes, so the display name can never
    // disagree with the offsets in use
    match env_zone() {
        // a directory or a file that is no TZif selects UTC in `cached`
        EnvZone::File(_, _) if cached().is_none() => return Some("Etc/UTC"),
        EnvZone::File(id, _) => return id,
        EnvZone::Rule(_) => return None,
        EnvZone::Utc => return Some("Etc/UTC"),
        EnvZone::Unset => {}
    }
    let path = b"/etc/localtime\0";
    let mut buf = [0u8; 256];
    let n = unsafe { torajs_syscall::readlink(path.as_ptr(), &mut buf) }.ok()?;
    if n == 0 || n >= buf.len() {
        // empty or truncated target — no reliable id.
        return None;
    }
    id_after_zoneinfo(&buf[..n])
}

/// CLDR en long display name for the host zone at `utc_secs` — e.g.
/// `"Japan Standard Time"`, or the daylight variant when DST is in
/// effect. `None` when the zone id is unknown or not in the table
/// (callers fall back to the numeric `GMT+HHMM` form).
pub fn zone_long_name(utc_secs: i64) -> Option<&'static str> {
    let id = zone_id()?;
    let (_, dst) = local_info(utc_secs);
    let names = &crate::tz_names::TZ_LONG_NAMES;
    let idx = names.binary_search_by(|(z, _, _)| (*z).cmp(id)).ok()?;
    let (_, std_name, dst_name) = names[idx];
    Some(if dst { dst_name } else { std_name })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn host_offset_plausible() {
        // host-zone offset for 2024-06-15T12:00:00Z: a whole-minute
        // multiple within ±14h (the IANA extreme). Loose enough to pass
        // in any CI timezone, strict enough to catch a parse that
        // returns garbage.
        let off = local_utoff(1_718_452_800);
        assert!((-50400..=50400).contains(&off), "off={off} out of ±14h");
        assert_eq!(off % 60, 0, "offset not a whole-minute multiple: {off}");
    }
}
