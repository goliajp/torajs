//! Where a `bench run` spends its wall time: seconds and counts per
//! activity, written next to the results. Nothing reads these numbers
//! back: no criterion, judgement or aggregate depends on them.
//!
//! Only the thread that runs the passes records; a clock that was never
//! started records nothing, so unit tests run without one.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use serde::Serialize;

/// One activity of the run. Every item is disjoint from every other, so
/// their sum and the remainder add up to the total.
#[derive(Debug, Clone, Copy)]
pub enum Item {
    VersionCheck,
    ReleaseBuild,
    OrderFile,
    ArtifactCacheCheck,
    VsPrecheck,
    /// building the calibration program, the floor probes and every
    /// probe read next to a cell
    Calibration,
    /// the runner version read again before every cell
    VersionDetect,
    /// compiles that are not timed: pass 1's first build, passes 2+
    CompileUntimed,
    /// hyperfine over the compile command
    CompileTiming,
    CompilePhases,
    /// artifact cache lookup, copy out of an entry, store
    CacheCopy,
    /// artifact size, sha256 and Mach-O shape
    ArtifactAnalysis,
    /// the untimed run whose stdout is compared with the expected one
    StdoutCheck,
    PeakThreads,
    WarmupRuns,
    TimedRuns,
    /// the process snapshot and pause after a busy probe; the cell's
    /// rerun lands in the items above
    BusyRedo,
}

impl Item {
    fn name(self) -> &'static str {
        match self {
            Item::VersionCheck => "version_check",
            Item::ReleaseBuild => "release_build",
            Item::OrderFile => "order_file",
            Item::ArtifactCacheCheck => "artifact_cache_check",
            Item::VsPrecheck => "vs_precheck",
            Item::Calibration => "calibration",
            Item::VersionDetect => "version_detect",
            Item::CompileUntimed => "compile_untimed",
            Item::CompileTiming => "compile_timing",
            Item::CompilePhases => "compile_phases",
            Item::CacheCopy => "cache_copy",
            Item::ArtifactAnalysis => "artifact_analysis",
            Item::StdoutCheck => "stdout_check",
            Item::PeakThreads => "peak_threads",
            Item::WarmupRuns => "warmup_runs",
            Item::TimedRuns => "timed_runs",
            Item::BusyRedo => "busy_redo",
        }
    }
}

#[derive(Debug, Clone, Copy, Default, Serialize)]
pub struct Spent {
    pub seconds: f64,
    pub count: u64,
}

#[derive(Debug, Clone, Serialize)]
pub struct PassSpan {
    pub pass: usize,
    /// seconds since the process started
    pub start_s: f64,
    pub end_s: f64,
}

/// Wall seconds of one run, from the process start to the moment the
/// results file is written.
#[derive(Debug, Clone, Serialize)]
pub struct Timings {
    pub total_s: f64,
    /// process start to the first cell's start; covered by the items
    pub before_first_cell_s: Option<f64>,
    pub passes: Vec<PassSpan>,
    pub items: BTreeMap<&'static str, Spent>,
    /// `total_s` minus every item
    pub remainder_s: f64,
}

struct Clock {
    start: Instant,
    first_cell: Option<f64>,
    passes: Vec<PassSpan>,
    items: BTreeMap<&'static str, Spent>,
}

thread_local! {
    static CLOCK: RefCell<Option<Clock>> = const { RefCell::new(None) };
}

pub fn start() {
    CLOCK.with(|c| {
        *c.borrow_mut() = Some(Clock {
            start: Instant::now(),
            first_cell: None,
            passes: Vec::new(),
            items: BTreeMap::new(),
        })
    });
}

fn with(f: impl FnOnce(&mut Clock)) {
    CLOCK.with(|c| {
        if let Some(clock) = c.borrow_mut().as_mut() {
            f(clock)
        }
    });
}

pub fn add(item: Item, spent: Duration, count: u64) {
    with(|c| {
        let e = c.items.entry(item.name()).or_default();
        e.seconds += spent.as_secs_f64();
        e.count += count;
    });
}

/// Runs `f` and books its wall time to `item` as one occurrence.
pub fn span<T>(item: Item, f: impl FnOnce() -> T) -> T {
    let t = Instant::now();
    let out = f();
    add(item, t.elapsed(), 1);
    out
}

/// Seconds since `start`; 0 when the clock is off.
pub fn now_s() -> f64 {
    let mut s = 0.0;
    with(|c| s = c.start.elapsed().as_secs_f64());
    s
}

pub fn mark_first_cell() {
    let now = now_s();
    with(|c| {
        c.first_cell.get_or_insert(now);
    });
}

pub fn pass(pass: usize, start_s: f64, end_s: f64) {
    with(|c| {
        c.passes.push(PassSpan {
            pass,
            start_s,
            end_s,
        })
    });
}

/// The record up to now; `None` when the clock is off.
pub fn finish() -> Option<Timings> {
    CLOCK.with(|c| {
        let c = c.borrow();
        let c = c.as_ref()?;
        let total_s = c.start.elapsed().as_secs_f64();
        let booked: f64 = c.items.values().map(|s| s.seconds).sum();
        Some(Timings {
            total_s,
            before_first_cell_s: c.first_cell,
            passes: c.passes.clone(),
            items: c.items.clone(),
            remainder_s: total_s - booked,
        })
    })
}

#[repr(C)]
struct Tm {
    sec: i32,
    min: i32,
    hour: i32,
    mday: i32,
    mon: i32,
    year: i32,
    wday: i32,
    yday: i32,
    isdst: i32,
    gmtoff: std::ffi::c_long,
    zone: *const std::ffi::c_char,
}

unsafe extern "C" {
    fn time(t: *mut i64) -> i64;
    fn localtime_r(t: *const i64, out: *mut Tm) -> *mut Tm;
}

/// Local time of day, `HH:MM:SS`.
pub fn clock_hms() -> String {
    let mut tm = Tm {
        sec: 0,
        min: 0,
        hour: 0,
        mday: 0,
        mon: 0,
        year: 0,
        wday: 0,
        yday: 0,
        isdst: 0,
        gmtoff: 0,
        zone: std::ptr::null(),
    };
    // SAFETY: both pointers are valid for the call; localtime_r writes
    // only into `tm`
    let ok = unsafe {
        let now = time(std::ptr::null_mut());
        !localtime_r(&now, &mut tm).is_null()
    };
    if !ok {
        return "??:??:??".into();
    }
    format!("{:02}:{:02}:{:02}", tm.hour, tm.min, tm.sec)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn items_and_remainder_add_up_to_the_total() {
        start();
        span(Item::WarmupRuns, || {
            std::thread::sleep(Duration::from_millis(5))
        });
        add(Item::TimedRuns, Duration::from_millis(3), 4);
        std::thread::sleep(Duration::from_millis(2));
        let t = finish().expect("clock started");
        let booked: f64 = t.items.values().map(|s| s.seconds).sum();
        assert!((booked + t.remainder_s - t.total_s).abs() < 1e-9);
        assert_eq!(t.items["timed_runs"].count, 4);
        assert_eq!(t.items["warmup_runs"].count, 1);
    }

    #[test]
    fn clock_reads_as_time_of_day() {
        let s = clock_hms();
        assert_eq!(s.len(), 8, "{s}");
        assert_eq!(&s[2..3], ":");
    }
}
