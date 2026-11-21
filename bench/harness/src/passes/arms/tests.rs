use super::*;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;

fn executable(path: &Path, body: &str) {
    std::fs::write(path, body).unwrap();
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).unwrap();
}

/// Cases whose program prints `hi` and appends its arm's name to `ran`.
fn cases(dir: &Path, names: &[&str]) -> Vec<Case> {
    names
        .iter()
        .map(|name| {
            let d = dir.join(name);
            std::fs::create_dir_all(&d).unwrap();
            std::fs::write(
                d.join("main.c"),
                format!("echo hi\necho \"$1\" >> {}\n", dir.join("ran").display()),
            )
            .unwrap();
            Case {
                name: (*name).into(),
                dir: d,
                expected_stdout: "hi\n".into(),
                run_warmup: 1,
                run_runs: 3,
                compile_warmup: 0,
                compile_runs: 1,
                tolerance: 0,
                args: Vec::new(),
            }
        })
        .collect()
}

/// A runner whose build appends `arm` to `built` and whose program
/// appends `arm` to `ran`.
fn runner(dir: &Path, name: &str, arm: &str) -> Runner {
    let build = dir.join("build.sh");
    executable(
        &build,
        "#!/bin/sh\necho \"$1\" >> \"$4\"\ncp \"$2\" \"$3\"\n",
    );
    Runner {
        name: name.into(),
        detect: "/bin/echo cp-1.0".into(),
        src_filename: "main.c".into(),
        compile: Some(format!(
            "/bin/sh {} {arm} {{src}} {{out}} {}",
            build.display(),
            dir.join("built").display()
        )),
        run: format!("/bin/sh {{out}} {arm}"),
        phases_env: None,
        cache: false,
    }
}

fn lines(path: &Path) -> Vec<String> {
    std::fs::read_to_string(path)
        .unwrap_or_default()
        .lines()
        .map(String::from)
        .collect()
}

fn passes<'a>(
    t: &'a Path,
    cases: &'a [Case],
    runners: &'a [Runner],
    control: Option<&'a Runner>,
    runs: usize,
    probe: Option<String>,
) -> Passes<'a> {
    Passes {
        cases,
        runners,
        runs,
        work_dir: t,
        workspace: t,
        seed: 7,
        calibration_bin: probe,
        cache: None,
        control,
    }
}

#[test]
fn the_start_arm_flips_by_case_and_pass() {
    for case in 0..65 {
        let starts: Vec<usize> = (1..=3).map(|pass| start_arm(case, pass)).collect();
        assert!(
            starts.contains(&0) && starts.contains(&1),
            "{case}: {starts:?}"
        );
    }
    assert_eq!(start_arm(0, 1), 1);
    assert_eq!(start_arm(1, 1), 0);
}

#[test]
fn both_arms_give_a_row_per_case_main_first() {
    let t = crate::testdir::TempDir::new("arms-rows");
    let cases = cases(&t.0, &["one", "two"]);
    let main = [runner(&t.0, "cp", "main")];
    let ctl = runner(&t.0, "cp-ctl", "ctl");
    let (rows, _) = passes(&t.0, &cases, &main, Some(&ctl), 2, None)
        .run()
        .unwrap();
    let names: Vec<(&str, &str)> = rows
        .iter()
        .map(|r| (r.case.as_str(), r.runtime.as_str()))
        .collect();
    assert_eq!(
        names,
        [
            ("one", "cp"),
            ("one", "cp-ctl"),
            ("two", "cp"),
            ("two", "cp-ctl")
        ]
    );
    assert!(rows.iter().all(|r| r.is_ok()), "{rows:?}");
    assert!(rows[0].compile_ms.is_some() && rows[1].compile_ms.is_none());
    // two passes of three measured runs each
    assert!(rows.iter().all(|r| r.run_samples_ms.len() == 6), "{rows:?}");
    let ran = lines(&t.0.join("ran"));
    let count = |arm: &str| ran.iter().filter(|l| *l == arm).count();
    assert_eq!(count("main"), count("ctl"));
}

/// Within a cell the main arm builds (its timed compile included) before
/// the control arm does, on every pass.
#[test]
fn the_main_arm_builds_first() {
    let t = crate::testdir::TempDir::new("arms-build");
    let cases = cases(&t.0, &["one"]);
    let main = [runner(&t.0, "cp", "main")];
    let ctl = runner(&t.0, "cp-ctl", "ctl");
    passes(&t.0, &cases, &main, Some(&ctl), 2, None)
        .run()
        .unwrap();
    let built = lines(&t.0.join("built"));
    // pass 1: the untimed build and one timed compile, then the control
    // arm; pass 2: one untimed build each
    assert_eq!(built, ["main", "main", "ctl", "main", "ctl"]);
}

#[test]
fn one_arm_failing_ends_the_cell_for_both() {
    let t = crate::testdir::TempDir::new("arms-fail");
    let cases = cases(&t.0, &["one"]);
    let main = [runner(&t.0, "cp", "main")];
    let mut ctl = runner(&t.0, "cp-ctl", "ctl");
    ctl.run = "/bin/sh -c false".into();
    let (rows, _) = passes(&t.0, &cases, &main, Some(&ctl), 1, None)
        .run()
        .unwrap();
    assert!(rows.iter().all(|r| r.status == Status::Failed), "{rows:?}");
    assert!(rows.iter().all(|r| r.run_ms.is_none()), "{rows:?}");
    let err = rows[0].error.as_deref().unwrap();
    assert!(err.contains("(cp-ctl)"), "{err}");
}

/// A probe that reads busy once after the first cell: the cell runs again,
/// and both arms run again with it.
#[test]
fn a_busy_cell_runs_again_with_both_arms() {
    let t = crate::testdir::TempDir::new("arms-redo");
    let counter = t.0.join("probes");
    let probe = t.0.join("probe.sh");
    // 5 floor probes and the pass's first probe take 18 runs; the cell's
    // closing probe (runs 19-21) is slow, every later one fast. a fast run
    // sleeps 300 ms: the other tests of the crate run alongside this one,
    // and their load moves a run by tens of ms, which crosses the 15 % busy
    // margin of a bare 4 ms shell run or a 50 ms sleep
    executable(
        &probe,
        &format!(
            "#!/bin/sh\nn=$(cat {c} 2>/dev/null || echo 0); n=$((n + 1)); echo $n > {c}\n\
             if [ \"$n\" -ge 19 ] && [ \"$n\" -le 21 ]; then sleep 1; else sleep 0.3; fi\n",
            c = counter.display()
        ),
    );
    let cases = cases(&t.0, &["one"]);
    let main = [runner(&t.0, "cp", "main")];
    let ctl = runner(&t.0, "cp-ctl", "ctl");
    let probe = Some(probe.to_string_lossy().to_string());
    let (rows, calibration) = passes(&t.0, &cases, &main, Some(&ctl), 1, probe)
        .run()
        .unwrap();
    assert_eq!(calibration[0].redone_cells, ["one × cp"]);
    assert!(rows.iter().all(|r| r.is_ok()), "{rows:?}");
    let built = lines(&t.0.join("built"));
    let ran = lines(&t.0.join("ran"));
    let count = |v: &[String], arm: &str| v.iter().filter(|l| *l == arm).count();
    // every try builds both arms (the main one twice: its timed compile
    // repeats until a try is kept); a loaded machine can add tries
    let tries = count(&built, "ctl");
    assert!(tries >= 2, "{built:?}");
    assert_eq!(count(&built, "main"), 2 * tries, "{built:?}");
    assert_eq!(count(&ran, "main"), count(&ran, "ctl"), "{ran:?}");
}

#[test]
fn without_a_control_arm_a_cell_is_one_row() {
    let t = crate::testdir::TempDir::new("arms-none");
    let cases = cases(&t.0, &["one"]);
    let main = [runner(&t.0, "cp", "main")];
    let (rows, _) = passes(&t.0, &cases, &main, None, 1, None).run().unwrap();
    assert_eq!(rows.len(), 1);
    assert!(rows[0].is_ok(), "{rows:?}");
}
