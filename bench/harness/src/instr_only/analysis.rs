//! The table an alternated run ends with, saved in its results file and
//! printed on stderr: over the rows with no failed pass, |delta| (the
//! two sides' least readings) and |median_delta| as shares of the
//! reference's least reading (median, p90, max; built programs and
//! `tr run` apart and together), the ten largest by |delta|, and a sign
//! test of delta grouped by which side ran first. It describes the run;
//! it judges no cell.

use serde::{Deserialize, Serialize};

use super::pair_row::PairRow;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub(crate) struct Spread {
    pub n: usize,
    pub median: Option<f64>,
    pub p90: Option<f64>,
    pub max: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct Group {
    /// `torajs`, `torajs-run` or `all`
    pub runtime: String,
    pub delta_rel: Spread,
    pub median_delta_rel: Spread,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct CellLine {
    pub case: String,
    pub runtime: String,
    pub delta: Option<i64>,
    pub delta_rel: Option<f64>,
    pub median_delta: Option<f64>,
    pub median_delta_rel: Option<f64>,
}

/// delta (candidate - reference) over the rows one side ran first in.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct SignGroup {
    pub first: String,
    pub pos: usize,
    pub neg: usize,
    pub zero: usize,
    pub median_delta: Option<i64>,
    /// two-sided exact binomial p of `pos` against `neg`
    pub p: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct Analysis {
    pub groups: Vec<Group>,
    pub top: Vec<CellLine>,
    pub by_first: Vec<SignGroup>,
}

fn rel(v: Option<f64>, r: &PairRow) -> Option<f64> {
    let base = r.sides.first()?.min.filter(|&m| m > 0)?;
    Some(v? / base as f64)
}

fn line(r: &PairRow) -> CellLine {
    CellLine {
        case: r.case.clone(),
        runtime: r.runtime.clone(),
        delta: r.delta,
        delta_rel: rel(r.delta.map(|d| d.unsigned_abs() as f64), r),
        median_delta: r.median_delta,
        median_delta_rel: rel(r.median_delta.map(f64::abs), r),
    }
}

fn spread(mut v: Vec<f64>) -> Spread {
    v.sort_by(f64::total_cmp);
    let at = |q: f64| (!v.is_empty()).then(|| v[((v.len() - 1) as f64 * q).round() as usize]);
    Spread {
        n: v.len(),
        median: at(0.5),
        p90: at(0.9),
        max: v.last().copied(),
    }
}

/// P(|X - n/2| >= |k - n/2|) for X ~ Binomial(n, 1/2).
pub(crate) fn sign_p(k: usize, n: usize) -> f64 {
    let mut pmf = vec![0.5f64.powi(n as i32); n + 1];
    for i in 1..=n {
        pmf[i] = pmf[i - 1] * (n - i + 1) as f64 / i as f64;
    }
    let far = (2 * k).abs_diff(n);
    let p: f64 = (0..=n)
        .filter(|&i| (2 * i).abs_diff(n) >= far)
        .map(|i| pmf[i])
        .sum();
    p.min(1.0)
}

fn sign_group(first: &str, lines: &[(&PairRow, CellLine)]) -> SignGroup {
    let mut d: Vec<i64> = lines
        .iter()
        .filter(|(r, _)| r.first.as_deref() == Some(first))
        .filter_map(|(_, l)| l.delta)
        .collect();
    d.sort_unstable();
    let pos = d.iter().filter(|&&x| x > 0).count();
    let neg = d.iter().filter(|&&x| x < 0).count();
    SignGroup {
        first: first.into(),
        pos,
        neg,
        zero: d.len() - pos - neg,
        median_delta: d.get(d.len() / 2).copied(),
        p: sign_p(pos, pos + neg),
    }
}

pub(crate) fn analyse(rows: &[PairRow]) -> Analysis {
    let lines: Vec<(&PairRow, CellLine)> = rows
        .iter()
        .filter(|r| r.status == "ok")
        .map(|r| (r, line(r)))
        .collect();
    let groups = ["torajs", "torajs-run", "all"]
        .iter()
        .map(|&rt| {
            let of = |f: fn(&CellLine) -> Option<f64>| {
                spread(
                    lines
                        .iter()
                        .filter(|(r, _)| rt == "all" || r.runtime == rt)
                        .filter_map(|(_, l)| f(l))
                        .collect(),
                )
            };
            Group {
                runtime: rt.into(),
                delta_rel: of(|l| l.delta_rel),
                median_delta_rel: of(|l| l.median_delta_rel),
            }
        })
        .collect();
    let mut top: Vec<CellLine> = lines.iter().map(|(_, l)| l.clone()).collect();
    top.sort_by(|a, b| {
        b.delta_rel
            .unwrap_or(0.0)
            .total_cmp(&a.delta_rel.unwrap_or(0.0))
    });
    top.truncate(10);
    let mut labels: Vec<&str> = rows.iter().filter_map(|r| r.first.as_deref()).collect();
    labels.sort_unstable();
    labels.dedup();
    Analysis {
        groups,
        top,
        by_first: labels.iter().map(|f| sign_group(f, &lines)).collect(),
    }
}

fn pct(v: Option<f64>) -> String {
    v.map_or("-".into(), |v| format!("{:.4}%", v * 100.0))
}

fn print_line(tag: &str, l: &CellLine) {
    let d = l.delta.map_or("-".into(), |d| d.to_string());
    let m = l.median_delta.map_or("-".into(), |m| m.to_string());
    eprintln!(
        "    {tag} {} {} |delta|/min {} ({d}) |median_delta|/min {} ({m})",
        l.case,
        l.runtime,
        pct(l.delta_rel),
        pct(l.median_delta_rel)
    );
}

pub(crate) fn print(a: &Analysis) {
    for g in &a.groups {
        let (d, s) = (&g.delta_rel, &g.median_delta_rel);
        eprintln!(
            "→ {} ({} cells): |delta|/min median {} p90 {} max {}; |median_delta|/min median {} p90 {} max {}",
            g.runtime,
            d.n,
            pct(d.median),
            pct(d.p90),
            pct(d.max),
            pct(s.median),
            pct(s.p90),
            pct(s.max)
        );
    }
    a.top.iter().for_each(|l| print_line("top", l));
    for s in &a.by_first {
        let m = s.median_delta.map_or("-".into(), |m| m.to_string());
        eprintln!(
            "→ first {}: delta +{} -{} ={} median {m} sign p {:.3}",
            s.first, s.pos, s.neg, s.zero, s.p
        );
    }
}
