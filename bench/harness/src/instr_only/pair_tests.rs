use std::path::Path;

use super::analysis::{analyse, sign_p};
use super::args::{parse, parse_side};
use super::pair_row::{Failure, PairRow, Reading, settle};
use super::stage::{first_side, slot_names};

fn s(v: &[&str]) -> Vec<String> {
    v.iter().map(|x| x.to_string()).collect()
}

#[test]
fn side_reads_label_dir_and_tr() {
    let a = parse_side("a=/art,tr=/x/tr").unwrap();
    assert_eq!(
        (a.label.as_str(), a.dir.as_path()),
        ("a", Path::new("/art"))
    );
    assert_eq!(a.tr.as_deref(), Some(Path::new("/x/tr")));
    assert!(parse_side("b=/art").unwrap().tr.is_none());
    assert!(parse_side("/art").is_err());
    assert!(parse_side("=/art").is_err());
}

#[test]
fn pair_flags_go_together() {
    let base = ["--instr-only", "--side", "a=/p", "--side", "b=/q"];
    let with = |extra: &[&str]| parse(&s(&[&base[..], extra].concat()));
    let ok = with(&["--passes", "5", "--swap-slots"]).unwrap();
    assert_eq!((ok.sides.len(), ok.passes, ok.swap_slots), (2, 5, true));
    assert!(with(&[]).is_err(), "--passes is required");
    assert!(with(&["--passes", "3", "--tr", "/t"]).is_err());
    assert!(with(&["--passes", "3", "--repeat", "2"]).is_err());
    assert!(with(&["--passes", "3", "--resolution", "/r"]).is_err());
    assert!(parse(&s(&["--instr-only", "--side", "a=/p", "--passes", "3"])).is_err());
    let same = [
        "--instr-only",
        "--side",
        "a=/p",
        "--side",
        "a=/q",
        "--passes",
        "1",
    ];
    assert!(parse(&s(&same)).is_err());
    assert!(parse(&s(&["--instr-only", "--passes", "3"])).is_err());
    assert!(parse(&s(&["--instr-only", "--swap-slots"])).is_err());
}

#[test]
fn turns_alternate_by_pass_and_by_row() {
    let order: Vec<usize> = (0..4).map(|p| first_side(0, p)).collect();
    assert_eq!(order, [0, 1, 0, 1]);
    assert_eq!(first_side(1, 0), 1);
    assert_eq!(slot_names(false), ["s0", "s1"]);
    assert_eq!(slot_names(true), ["s1", "s0"]);
}

fn reading(instructions: u64) -> Reading {
    Reading {
        instructions,
        cycles: 1,
        code: Some(0),
        signal: None,
        stdout_match: true,
    }
}

/// A row whose sides ran `p` and `q`, first pass included.
fn row(case: &str, p: &[u64], q: &[u64]) -> PairRow {
    let mut r = PairRow::new(case, "torajs", ["a", "b"]);
    r.sides[0].passes = p.iter().copied().map(reading).collect();
    r.sides[1].passes = q.iter().copied().map(reading).collect();
    r.same_artifact = Some(true);
    r
}

#[test]
fn settle_keeps_the_least_the_median_and_the_work() {
    let mut rows = vec![
        row("startup", &[1, 100, 90], &[1, 95, 120]),
        row("fib", &[0, 1100, 1090, 1095], &[9999, 1200, 1093, 1094]),
    ];
    settle(&mut rows);
    assert_eq!(rows[0].mins(), Some((90, 95)));
    assert_eq!(rows[0].sides[0].median, Some(95.0));
    assert_eq!(rows[1].delta, Some(3));
    assert_eq!(rows[1].sides[0].work, Some(1000));
    assert_eq!(rows[1].sides[1].work, Some(998));
    // the discarded first pass (9999) is in neither statistic
    assert_eq!(rows[1].sides[0].median, Some(1095.0));
    assert_eq!(rows[1].sides[1].median, Some(1094.0));
    assert_eq!(rows[1].median_delta, Some(-1.0));
    assert_eq!(rows[1].failure, None);
    let mut even = vec![row("x", &[0, 10, 13], &[0, 10, 11])];
    settle(&mut even);
    assert_eq!(even[0].sides[0].median, Some(11.5));
}

/// Fails pass `pass` of side `i` the way the measuring loop does.
fn fail_pass(r: &mut PairRow, i: usize, pass: usize, signal: i32) {
    let p = &mut r.sides[i].passes[pass];
    (p.code, p.signal, p.stdout_match) = (None, Some(signal), false);
    r.fail_side(i, format!("pass {pass}: signal {signal}"));
}

#[test]
fn a_failed_pass_classifies_the_row_and_stays_out_of_the_statistics() {
    let mut rows = vec![
        // the reference's second kept pass was cut short and reads low
        row("fib", &[0, 100_000, 50_000], &[0, 100_010, 100_020]),
        row("fib", &[0, 100_000, 100_050], &[0, 100_016, 100_060]),
        // a crash in the candidate's discarded first pass still counts
        row("up", &[0, 10, 11], &[0, 10, 11]),
    ];
    fail_pass(&mut rows[0], 0, 2, 5);
    fail_pass(&mut rows[1], 0, 1, 5);
    fail_pass(&mut rows[1], 1, 2, 5);
    fail_pass(&mut rows[2], 1, 0, 11);
    settle(&mut rows);
    assert_eq!(rows[0].sides[0].min, Some(100_000));
    assert_eq!(rows[0].sides[0].median, Some(100_000.0));
    assert_eq!(rows[0].delta, Some(10));
    assert_eq!(rows[0].failure, Some(Failure::FailedReference));
    assert_eq!(rows[0].failed_sides, ["a"]);
    // both sides failed: the candidate's failure decides
    assert_eq!(rows[1].failure, Some(Failure::FailedCandidate));
    assert_eq!(rows[2].failure, Some(Failure::FailedCandidate));
    assert!(rows.iter().all(|r| r.status == "failed"));
    let an = analyse(&rows);
    assert_eq!(an.groups[2].delta_rel.n, 0, "failed rows are not analysed");
}

#[test]
fn analysis_reads_both_deltas_and_the_sign_test() {
    assert_eq!(sign_p(5, 10), 1.0);
    assert!((sign_p(0, 10) - 2.0 / 1024.0).abs() < 1e-12);
    assert!((sign_p(9, 10) - 22.0 / 1024.0).abs() < 1e-12);
    let mut rows = vec![
        row("x", &[0, 10, 10], &[0, 12, 14]),
        row("y", &[0, 10, 10], &[0, 9, 9]),
        row("z", &[0, 10, 10], &[0, 11, 11]),
    ];
    rows[0].first = Some("a".into());
    rows[1].first = Some("b".into());
    rows[2].first = Some("a".into());
    settle(&mut rows);
    let an = analyse(&rows);
    assert_eq!(an.by_first.len(), 2);
    let a = &an.by_first[0];
    assert_eq!((a.first.as_str(), a.pos, a.neg), ("a", 2, 0));
    assert_eq!(an.by_first[1].neg, 1);
    assert_eq!(an.groups[2].delta_rel.n, 3);
    assert_eq!(an.groups[2].median_delta_rel.max, Some(0.3));
    assert_eq!(an.top[0].case, "x");
    assert_eq!(an.top[0].median_delta, Some(3.0));
}

/// A results file written before the machine record existed.
const OLD_PAIR_FILE: &str = r#"{
  "mode": "instr-only-pair",
  "started_at": "2026-11-20T01:02:03Z",
  "host": "bench.local",
  "git_sha": "abc",
  "meta": {"os_build": "26C101", "boot_time": 1763190000,
           "harness_src_sha256": "00", "env_note": "n"},
  "passes": 3,
  "tr": [null, "/x/tr"],
  "tr_sha256": [null, "ff"],
  "artifact_dirs": ["/a", "/b"],
  "slots": ["s0", "s1"],
  "order": "o",
  "load1": {"first": 1.0, "last": 1.5, "max": 2.0},
  "wall_s": 9.5,
  "rows": [],
  "analysis": null
}"#;

#[test]
fn a_pair_file_without_a_machine_record_still_reads() {
    let r: super::pair_row::PairReport = serde_json::from_str(OLD_PAIR_FILE).unwrap();
    assert_eq!(r.host, "bench.local");
    assert_eq!(r.machine, crate::report::machine::Machine::default());
    let mut v = serde_json::to_value(&r).unwrap();
    v["machine"]["id"] = "0123456789ab".into();
    let back: super::pair_row::PairReport = serde_json::from_value(v).unwrap();
    assert_eq!(back.machine.id.as_deref(), Some("0123456789ab"));
}
