//! One (case, runtime) row of a results file.

#[derive(Debug, Clone, Default, serde::Serialize)]
pub struct RunOutcome {
    pub case: String,
    pub runtime: String,
    pub runtime_version: Option<String>,
    pub status: Status,
    pub compile_ms: Option<f64>,
    pub run_ms: Option<f64>,
    pub run_stddev_ms: Option<f64>,
    /// Peak resident set size of the run step, in KiB: the largest over
    /// every measured run. `None` when not measured.
    pub max_rss_kb: Option<u64>,
    /// Size in bytes of the compiled artifact, for runners that produce one.
    /// `None` for interpreted runners (bun/node/python; tr-interp).
    pub artifact_bytes: Option<u64>,
    /// SHA-256 (hex) of the compiled artifact's contents. The actual
    /// "machine code unchanged" signal: equal size does NOT imply
    /// equal code — Mach-O 16 KiB segment alignment absorbs small
    /// text-section deltas, so a size-only comparison reports
    /// "identical" across real codegen changes (observed: the Cluster
    /// E inliner firing on 8 bench cases with every artifact size
    /// unchanged). `None` for interpreted runners and for result
    /// files written before this field existed.
    pub artifact_sha256: Option<String>,
    /// The artifact and compile_ms came from the artifact cache, not
    /// from a compile in this run.
    pub cached: bool,
    /// The cache had an entry for this cell, but the copy taken from it
    /// did not have the digest recorded when the entry was stored: the
    /// entry was removed and the cell compiled instead.
    pub cache_rejected: Option<CacheRejected>,
    /// The version the cache check keyed this runner by, when the
    /// runner's version at this cell was another one: the cell neither
    /// looked an entry up nor stored one.
    pub version_at_check: Option<String>,
    pub stdout_match: Option<bool>,
    pub error: Option<String>,
    /// The run step's raw wall-clock samples (ms), every pass
    /// concatenated, so a reader can redo the statistics.
    #[serde(default)]
    pub run_samples_ms: Vec<f64>,
    pub run_min_ms: Option<f64>,
    /// Kernel resource account of the run step (macOS
    /// `proc_pid_rusage`): medians across runs, footprint the largest.
    pub user_ms: Option<f64>,
    pub system_ms: Option<f64>,
    pub instructions: Option<u64>,
    pub cycles: Option<u64>,
    pub pinstructions: Option<u64>,
    pub pcycles: Option<u64>,
    pub phys_footprint_kb: Option<u64>,
    pub pageins: Option<u64>,
    pub diskio_read_bytes: Option<u64>,
    pub diskio_written_bytes: Option<u64>,
    /// `wait4` account of the run step, medians across runs: minor
    /// and major page faults, voluntary + involuntary context switches.
    pub minor_faults: Option<u64>,
    pub major_faults: Option<u64>,
    pub ctx_switches: Option<u64>,
    /// Compile-phase wall times (ms) from one extra untimed compile,
    /// for runners with a `phases_env`: `label` and `parent/label`.
    pub compile_phases_ms: Option<std::collections::BTreeMap<String, f64>>,
    /// Mach-O shape of the artifact (first pass): file bytes per
    /// segment, bytes per `__SEGMENT,__section`, symbol-table entries.
    pub artifact_segments: Option<std::collections::BTreeMap<String, u64>>,
    pub artifact_sections: Option<std::collections::BTreeMap<String, u64>>,
    pub artifact_symbols: Option<u64>,
    /// Most threads seen in the run step's process (first pass), from
    /// one extra untimed run polled every 100 µs: a lower bound.
    pub peak_threads: Option<u32>,
    /// Run-step attempts of a comparator that died to a signal and
    /// were run again; a row that still failed after the last retry
    /// carries the final error in `error`.
    pub retries: Vec<crate::run_step::Retry>,
    /// Wall time this row took, summed over every pass, probes and
    /// redos next to it included; read by no criterion.
    pub wall_ms: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct CacheRejected {
    /// Recorded when the entry was stored.
    pub recorded: String,
    /// Of the copy, `None` when it could not be made or read back.
    pub copied: Option<String>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    #[default]
    Ok,
    Skipped,
    Failed,
}

impl RunOutcome {
    pub(crate) fn new(case: &str, runtime: &str) -> Self {
        Self {
            case: case.into(),
            runtime: runtime.into(),
            ..Self::default()
        }
    }

    pub(crate) fn skip(case: &str, runtime: &str, reason: String) -> Self {
        Self {
            status: Status::Skipped,
            error: Some(reason),
            ..Self::new(case, runtime)
        }
    }

    pub fn is_ok(&self) -> bool {
        self.status != Status::Failed
    }
}
