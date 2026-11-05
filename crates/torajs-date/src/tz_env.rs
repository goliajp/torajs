//! The zone the `TZ` environment variable selects, read the way the C
//! library reads it (POSIX.1-2017 §8.3): an optional leading `:`, then
//! a zone file (an absolute path, or an id under the system zoneinfo
//! directories), else a POSIX rule string such as `JST-9` or
//! `EST5EDT,M3.2.0,M11.1.0`. A value that is neither selects UTC.

use crate::civil::{civil_from_days, days_from_civil};

unsafe extern "C" {
    // torajs-process — borrowed lookup in the kernel envp block
    // (cargo test links the lib.rs stub instead).
    fn __torajs_env_lookup_raw(name: *const u8, name_len: i64, out_len: *mut i64) -> *const u8;
}

#[derive(Clone, Copy)]
pub(crate) enum EnvZone {
    /// unset: the system zone (`/etc/localtime`) applies
    Unset,
    /// a zone file: its IANA id when the path names one, and the
    /// NUL-terminated path
    File(Option<&'static str>, &'static [u8]),
    /// a POSIX rule string
    Rule(PosixTz),
    /// set, but neither a zone file nor a rule string
    Utc,
}

// Probed once; every getter and formatter flows through the zone
// cache in `tz`, so the choice is uniform across the whole Date surface.
static mut TZ_ENV: EnvZone = EnvZone::Unset;
static mut TZ_ENV_TRIED: bool = false;

pub(crate) fn env_zone() -> EnvZone {
    unsafe {
        if !(&raw const TZ_ENV_TRIED).read() {
            (&raw mut TZ_ENV_TRIED).write(true);
            (&raw mut TZ_ENV).write(read_tz_env());
        }
        (&raw const TZ_ENV).read()
    }
}

fn read_tz_env() -> EnvZone {
    let mut len: i64 = 0;
    let ptr = unsafe { __torajs_env_lookup_raw(b"TZ".as_ptr(), 2, &mut len) };
    if ptr.is_null() {
        return EnvZone::Unset;
    }
    zone_named(unsafe { core::slice::from_raw_parts(ptr, len as usize) })
}

pub(crate) fn zone_named(value: &[u8]) -> EnvZone {
    let bytes = value.strip_prefix(b":").unwrap_or(value);
    let Ok(name) = core::str::from_utf8(bytes) else {
        return EnvZone::Utc;
    };
    if name.is_empty() {
        return EnvZone::Utc;
    }
    let dirs: &[&str] = if name.starts_with('/') {
        &[""]
    } else {
        &["/var/db/timezone/zoneinfo/", "/usr/share/zoneinfo/"]
    };
    for dir in dirs {
        let path = [dir, name, "\0"].concat();
        if let Ok(fd) =
            unsafe { torajs_syscall::open(path.as_ptr(), torajs_syscall::sysno::O_RDONLY) }
        {
            let _ = torajs_syscall::close(fd);
            let path: &'static [u8] = Box::leak(path.into_bytes().into_boxed_slice());
            return EnvZone::File(id_after_zoneinfo(&path[..path.len() - 1]), path);
        }
    }
    match PosixTz::parse(bytes) {
        Some(rule) => EnvZone::Rule(rule),
        None => EnvZone::Utc,
    }
}

/// The IANA id in a zone file path: what follows its last `zoneinfo/`
/// segment (`/usr/share/zoneinfo/Asia/Tokyo` → `Asia/Tokyo`).
pub(crate) fn id_after_zoneinfo(path: &[u8]) -> Option<&'static str> {
    let marker = b"zoneinfo/";
    let start = path
        .windows(marker.len())
        .rposition(|w| w == marker)?
        .checked_add(marker.len())?;
    let id = core::str::from_utf8(&path[start..]).ok()?;
    if id.is_empty() {
        return None;
    }
    // 'static via a one-time leak — the id lives for the process.
    Some(Box::leak(String::from(id).into_boxed_str()))
}

/// A POSIX `TZ` rule: a standard offset, and optionally a daylight
/// offset with the two rules that start and end it. Offsets are
/// seconds east of UTC.
#[derive(Clone, Copy)]
pub(crate) struct PosixTz {
    std: i32,
    dst: Option<Dst>,
}

#[derive(Clone, Copy)]
struct Dst {
    utoff: i32,
    start: Change,
    end: Change,
}

/// A day rule and the local wall time (seconds) the change happens at.
#[derive(Clone, Copy)]
struct Change {
    day: Day,
    time: i32,
}

#[derive(Clone, Copy)]
enum Day {
    /// `Jn`: day 1..=365, February 29 never counted
    Julian(u16),
    /// `n`: day 0..=365, February 29 counted in leap years
    Ordinal(u16),
    /// `Mm.w.d`: weekday `d` (0 = Sunday) of week `w` (5 = last) of month `m`
    Month(u8, u8, u8),
}

/// Byte cursor over a rule string.
struct Cur<'a>(&'a [u8]);

impl Cur<'_> {
    fn peek(&self) -> Option<u8> {
        self.0.first().copied()
    }

    fn eat(&mut self, b: u8) -> bool {
        let hit = self.peek() == Some(b);
        if hit {
            self.0 = &self.0[1..];
        }
        hit
    }

    fn num(&mut self, max: u32) -> Option<u32> {
        let n = self.0.iter().take_while(|b| b.is_ascii_digit()).count();
        if n == 0 || n > 3 {
            return None;
        }
        let v = self.0[..n]
            .iter()
            .fold(0, |a, b| a * 10 + (b - b'0') as u32);
        self.0 = &self.0[n..];
        (v <= max).then_some(v)
    }

    /// A zone abbreviation: three or more letters, or `<...>` holding
    /// three or more letters, digits and signs.
    fn name(&mut self) -> Option<()> {
        let quoted = self.eat(b'<');
        let ok = |b: &u8| {
            b.is_ascii_alphabetic() || (quoted && (b.is_ascii_digit() || *b == b'+' || *b == b'-'))
        };
        let n = self.0.iter().take_while(|b| ok(b)).count();
        self.0 = &self.0[n..];
        (n >= 3 && (!quoted || self.eat(b'>'))).then_some(())
    }

    /// `[+-]hh[:mm[:ss]]` in seconds, hours up to `max_h`.
    fn hms(&mut self, max_h: u32) -> Option<i32> {
        let neg = self.eat(b'-');
        if !neg {
            self.eat(b'+');
        }
        let mut s = self.num(max_h)? * 3600;
        if self.eat(b':') {
            s += self.num(59)? * 60;
            if self.eat(b':') {
                s += self.num(59)?;
            }
        }
        Some(if neg { -(s as i32) } else { s as i32 })
    }

    fn change(&mut self) -> Option<Change> {
        let day = if self.eat(b'J') {
            Day::Julian(self.num(365).filter(|&n| n >= 1)? as u16)
        } else if self.eat(b'M') {
            let m = self.num(12).filter(|&m| m >= 1)?;
            self.eat(b'.').then_some(())?;
            let w = self.num(5).filter(|&w| w >= 1)?;
            self.eat(b'.').then_some(())?;
            Day::Month(m as u8, w as u8, self.num(6)? as u8)
        } else {
            Day::Ordinal(self.num(365)? as u16)
        };
        let time = if self.eat(b'/') { self.hms(167)? } else { 7200 };
        Some(Change { day, time })
    }
}

impl PosixTz {
    /// `std offset [dst [offset] [,start[/time],end[/time]]]`; a daylight
    /// zone with no rules takes the US rules, as glibc and musl do.
    pub(crate) fn parse(s: &[u8]) -> Option<PosixTz> {
        let mut c = Cur(s);
        c.name()?;
        let std = -c.hms(24)?;
        if c.peek().is_none() {
            return Some(PosixTz { std, dst: None });
        }
        c.name()?;
        let utoff = match c.peek() {
            None | Some(b',') => std + 3600,
            _ => -c.hms(24)?,
        };
        let (start, end) = if c.eat(b',') {
            let start = c.change()?;
            c.eat(b',').then_some(())?;
            (start, c.change()?)
        } else {
            let us = |m, w| Change {
                day: Day::Month(m, w, 0),
                time: 7200,
            };
            (us(3, 2), us(11, 1))
        };
        c.peek().is_none().then_some(PosixTz {
            std,
            dst: Some(Dst { utoff, start, end }),
        })
    }

    /// `(UT offset seconds, is-DST)` effective at `t` (seconds since
    /// the epoch).
    pub(crate) fn info_at(&self, t: i64) -> (i32, bool) {
        let Some(dst) = self.dst else {
            return (self.std, false);
        };
        let (year, _, _) = civil_from_days((t + self.std as i64).div_euclid(86400));
        // a start happens on standard wall time, an end on daylight
        let start = dst.start.local_secs(year) - self.std as i64;
        let end = dst.end.local_secs(year) - dst.utoff as i64;
        let in_dst = if start < end {
            start <= t && t < end
        } else {
            !(end <= t && t < start)
        };
        if in_dst {
            (dst.utoff, true)
        } else {
            (self.std, false)
        }
    }
}

impl Change {
    /// Seconds since the epoch, on the zone's wall clock, of this change
    /// in `year`.
    fn local_secs(&self, year: i32) -> i64 {
        let jan1 = days_from_civil(year, 1, 1);
        let leap = days_from_civil(year, 3, 1) - days_from_civil(year, 2, 28) == 2;
        let day = match self.day {
            Day::Julian(n) => jan1 + n as i64 - 1 + (leap && n >= 60) as i64,
            Day::Ordinal(n) => jan1 + n as i64,
            Day::Month(m, w, d) => {
                let first = days_from_civil(year, m as u32, 1);
                let next = if m == 12 {
                    days_from_civil(year + 1, 1, 1)
                } else {
                    days_from_civil(year, m as u32 + 1, 1)
                };
                // 1970-01-01 was a Thursday (weekday 4)
                let mut day = first + (d as i64 - (first + 4)).rem_euclid(7) + 7 * (w as i64 - 1);
                while day >= next {
                    day -= 7;
                }
                day
            }
        };
        day * 86400 + self.time as i64
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rule(s: &str) -> PosixTz {
        PosixTz::parse(s.as_bytes()).unwrap_or_else(|| panic!("{s} did not parse"))
    }

    // 2024-01-15T00:00Z and 2024-07-15T00:00Z
    const JAN: i64 = 1_705_276_800;
    const JUL: i64 = 1_721_001_600;

    #[test]
    fn fixed_offsets() {
        for (s, off) in [
            ("JST-9", 32400),
            ("EST5", -18000),
            ("<+0530>-5:30", 19800),
            ("ABC+3:30", -12600),
            ("<-03>3", -10800),
            ("UTC0", 0),
        ] {
            assert_eq!(rule(s).info_at(JAN), (off, false), "{s}");
            assert_eq!(rule(s).info_at(JUL), (off, false), "{s}");
        }
    }

    #[test]
    fn daylight_rules() {
        for s in [
            "EST5EDT",
            "EST5EDT,M3.2.0,M11.1.0",
            "EST5EDT4,M3.2.0/2,M11.1.0/2",
        ] {
            assert_eq!(rule(s).info_at(JAN), (-18000, false), "{s}");
            assert_eq!(rule(s).info_at(JUL), (-14400, true), "{s}");
        }
        // southern hemisphere: daylight spans the new year
        let aus = rule("AEST-10AEDT,M10.1.0,M4.1.0/3");
        assert_eq!(aus.info_at(JAN), (39600, true));
        assert_eq!(aus.info_at(JUL), (36000, false));
        // 2024-03-10 is the second Sunday of March: 02:00 EST is 07:00Z
        let ny = rule("EST5EDT,M3.2.0,M11.1.0");
        let mar10 = days_from_civil(2024, 3, 10) * 86400;
        assert!(!ny.info_at(mar10 + 7 * 3600 - 1).1);
        assert!(ny.info_at(mar10 + 7 * 3600).1);
        // 2024-11-03 02:00 EDT is 06:00Z
        let nov3 = days_from_civil(2024, 11, 3) * 86400;
        assert!(ny.info_at(nov3 + 6 * 3600 - 1).1);
        assert!(!ny.info_at(nov3 + 6 * 3600).1);
        // Julian and ordinal day rules: day 60 is March 1 (J) or
        // February 29 (0-based, leap 2024)
        let j = rule("XST5XDT,J60,J300");
        let mar1 = days_from_civil(2024, 3, 1) * 86400;
        assert!(j.info_at(mar1 + 7 * 3600).1);
        assert!(!j.info_at(mar1 + 7 * 3600 - 1).1);
        let n = rule("XST5XDT,59,299");
        let feb29 = days_from_civil(2024, 2, 29) * 86400;
        assert!(n.info_at(feb29 + 7 * 3600).1);
        assert!(!n.info_at(feb29 + 7 * 3600 - 1).1);
    }

    #[test]
    fn rejects_non_rules() {
        for s in [
            "",
            "foo",
            "ABC",
            "AB-1",
            "JST",
            "JST-9x",
            "<+05>",
            "JST-25",
            "EST5EDT,M3.2.0",
            "EST5EDT,M13.1.0,M11.1.0",
            "EST5EDT,M3.6.0,M11.1.0",
            "Nope/Zone",
        ] {
            assert!(PosixTz::parse(s.as_bytes()).is_none(), "{s}");
        }
    }

    #[test]
    fn tz_value_names_zone_file_rule_or_utc() {
        for (v, id) in [
            ("Asia/Tokyo", Some("Asia/Tokyo")),
            (":Asia/Tokyo", Some("Asia/Tokyo")),
            ("/usr/share/zoneinfo/Asia/Tokyo", Some("Asia/Tokyo")),
            (":/usr/share/zoneinfo/Asia/Tokyo", Some("Asia/Tokyo")),
        ] {
            match zone_named(v.as_bytes()) {
                EnvZone::File(got, path) => {
                    assert_eq!(got, id, "{v}");
                    let tz = crate::tz::read_file(path).and_then(|b| crate::tzif::parse_tzif(&b));
                    assert_eq!(tz.expect("tzif").utoff_at(0), 32400, "{v}");
                }
                _ => panic!("{v} did not resolve to a zone file"),
            }
        }
        for v in ["JST-9", ":JST-9", "EST5EDT,M3.2.0,M11.1.0"] {
            assert!(matches!(zone_named(v.as_bytes()), EnvZone::Rule(_)), "{v}");
        }
        // `/nonexistent` exists on some hosts (a home directory of system
        // users), and opening a directory succeeds on Linux
        for v in ["", ":", "Nope/Zone", "foo", "/torajs-no-such-dir/zone"] {
            assert!(matches!(zone_named(v.as_bytes()), EnvZone::Utc), "{v}");
        }
    }
}
