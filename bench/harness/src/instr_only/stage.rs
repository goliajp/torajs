//! Copying the two sides of an alternated run into equal-length paths
//! (`s0/`, `s1/`) before anything is measured: the path is in argv, and
//! argv length moves the initial stack. `--swap-slots` puts the reference
//! in `s1/` and the candidate in `s0/`, so two A/A runs with the slots
//! swapped tell a slot's effect from the order's.

use std::path::{Path, PathBuf};

use anyhow::{Context, Result};

use super::args::Side;
use crate::bench::out_name;
use crate::case::Case;

pub(crate) struct Staged {
    pub slot: PathBuf,
    /// the tr copied into the slot
    pub tr: Option<String>,
    pub tr_sha256: Option<String>,
}

/// The slot directory name each side is staged in, reference first.
pub(crate) fn slot_names(swap: bool) -> [String; 2] {
    let [a, b] = if swap { [1, 0] } else { [0, 1] };
    [format!("s{a}"), format!("s{b}")]
}

/// Copies the side's tr and every case's artifact under `work/<slot>/`.
pub(crate) fn stage(work: &Path, slot: &str, side: &Side, cases: &[Case]) -> Result<Staged> {
    let slot = work.join(slot);
    std::fs::create_dir_all(&slot)?;
    for c in cases {
        let name = out_name(&c.name, "torajs");
        let from = side.dir.join(&name);
        if from.exists() {
            std::fs::copy(&from, slot.join(&name))
                .with_context(|| format!("staging {}", from.display()))?;
        }
    }
    let (tr, tr_sha256) = match &side.tr {
        Some(t) => {
            let bytes = std::fs::read(t).with_context(|| format!("reading {}", t.display()))?;
            let to = slot.join("tr");
            std::fs::write(&to, &bytes).with_context(|| format!("staging {}", t.display()))?;
            std::fs::set_permissions(&to, std::fs::metadata(t)?.permissions())?;
            (
                Some(to.to_string_lossy().into_owned()),
                Some(crate::artifact_cache::sha256_hex(&bytes)),
            )
        }
        None => (None, None),
    };
    Ok(Staged {
        slot,
        tr,
        tr_sha256,
    })
}

/// The side that runs first in pass `pass` of row `row`: the start
/// alternates from row to row and from pass to pass (a b, b a, a b, …),
/// so a drift within a cell lands on both sides alike.
pub(crate) fn first_side(row: usize, pass: usize) -> usize {
    (row + pass) % 2
}
