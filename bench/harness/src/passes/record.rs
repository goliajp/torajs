//! One pass's probe readings and the closing judgement of its cells.

use crate::machine_probe::{Reading, is_clean};
use crate::report::Calibration;

/// A pass whose calibration readings differ by more than this ran on
/// a machine that changed under it.
const CALIBRATION_DRIFT_PCT: f64 = 3.0;

/// One pass's probe readings as they come.
pub(super) struct PassRecord {
    pass: usize,
    readings: Vec<Reading>,
    pub(super) redone: Vec<String>,
    dirty: Vec<String>,
}

impl PassRecord {
    pub(super) fn new(pass: usize) -> Self {
        Self {
            pass,
            readings: Vec::new(),
            redone: Vec::new(),
            dirty: Vec::new(),
        }
    }

    pub(super) fn note(&mut self, r: Reading) -> Reading {
        self.readings.push(r);
        r
    }
}

/// Judges every accepted cell's brackets again against the final floor:
/// a floor that fell after a cell was accepted can turn its probes busy.
pub(super) fn finish(
    recs: Vec<PassRecord>,
    brackets: &[Vec<(String, f64, f64)>],
    floor_ms: f64,
) -> Vec<Calibration> {
    recs.into_iter()
        .zip(brackets)
        .map(|(mut rec, br)| {
            for (label, pre, post) in br {
                if !(is_clean(*pre, floor_ms) && is_clean(*post, floor_ms)) {
                    // no process list exists for these: the probes were clean when read
                    eprintln!(
                        "⚠ {label}: probe {pre:.3} / {post:.3} ms is busy against the final floor \
                         {floor_ms:.3}; pass {} is contaminated",
                        rec.pass
                    );
                    rec.dirty.push(label.clone());
                }
            }
            let first = rec.readings.first().copied();
            let last = rec.readings.last().copied();
            let ms: Vec<f64> = rec.readings.iter().map(|r| r.ms).collect();
            let loads: Vec<f64> = rec.readings.iter().filter_map(|r| r.load1).collect();
            let start_ms = first.map_or(0.0, |r| r.ms);
            let end_ms = last.map_or(0.0, |r| r.ms);
            Calibration {
                pass: rec.pass,
                start_ms,
                end_ms,
                start_instructions: first.and_then(|r| r.instructions),
                end_instructions: last.and_then(|r| r.instructions),
                unstable: ((end_ms - start_ms) / start_ms * 100.0).abs() > CALIBRATION_DRIFT_PCT,
                floor_ms,
                probes: ms.len(),
                probe_max_ms: ms.iter().copied().fold(0.0, f64::max),
                probes_busy: ms.iter().filter(|m| !is_clean(**m, floor_ms)).count(),
                load1_start: first.and_then(|r| r.load1),
                load1_max: loads.iter().copied().reduce(f64::max),
                load1_end: last.and_then(|r| r.load1),
                redone_cells: rec.redone,
                contaminated: !rec.dirty.is_empty(),
                dirty_cells: rec.dirty,
            }
        })
        .collect()
}
