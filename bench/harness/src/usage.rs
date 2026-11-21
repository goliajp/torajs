//! `bench-harness --help`.

pub fn print_usage() {
    println!("bench-harness — torajs cross-runtime benchmark harness");
    println!();
    println!("USAGE:");
    println!("    bench-harness <COMMAND> [args]");
    println!();
    println!("COMMANDS:");
    println!("    list                          list cases and runners (with detected versions)");
    println!("    run [case ...]                run all cases (or the named ones)");
    println!(
        "                                  default runtimes: torajs · torajs-run · rust · rust-fast ·"
    );
    println!(
        "                                  c · c-fast · go · go-fast · bun-aot · bun-aot-fast ·"
    );
    println!("                                  bun-jsc · node-v8 · deno-aot · deno-v8");
    println!("        --all                     also include python (several times slower alone)");
    println!("        --runtime r1,r2           explicit comma-separated runtime list (overrides");
    println!("                                  both --all and the default set)");
    println!("        --head-sha SHA            stamp results with this source id (the runner's");
    println!("                                  own git HEAD names its CHECKOUT, a different");
    println!("                                  thing whenever the tree arrived by rsync)");
    println!(
        "        --runs N                  N full interleaved passes; row = median run_ms + MAD"
    );
    println!("        --seed N                  replay a run's per-pass shuffle order");
    println!("        --control-tr PATH         with `--runtime torajs` alone: build each case");
    println!("                                  with this tr too and time both builds in turn");
    println!("                                  in every cell (rows `torajs-ctl`, `paired_arms`)");
    println!("        --control-head-sha SHA    the source PATH was built from, as stamped");
    println!(
        "        --self                    per-commit fast path: torajs runtimes only (~3-4×;"
    );
    println!("                                  phase-close must still run the default matrix)");
    println!(
        "        --vs <baseline.json>      artifact-precheck: skip timed runs if every torajs"
    );
    println!(
        "                                  artifact is byte-identical to baseline (else full run)"
    );
    println!("        --no-save                 don't write results/<file>.json");
    println!(
        "        --artifact-only           compile each selected cell once, untimed, run nothing"
    );
    println!(
        "                                  and print `artifact <case> <runtime> <bytes> <sha256>"
    );
    println!(
        "                                  <status>` per cell (e.g. `--runtime rust --artifact-only`"
    );
    println!(
        "                                  for rust's default-tier artifact bytes); saves nothing"
    );
    println!(
        "        --instr-only              per case: tr build once, the program once, tr run once,"
    );
    println!("                                  ASLR off, fixed hash keys; no timing. Rows carry");
    println!(
        "                                  instructions, work (minus `startup`), artifact bytes,"
    );
    println!(
        "                                  sha256, stdout match; written to results/instr-only/"
    );
    println!(
        "          --tr PATH               measure this tr (default: release-build the workspace's)"
    );
    println!("          --artifact-dir DIR      build into DIR and keep the artifacts there");
    println!(
        "          --no-build              run the artifacts an earlier run kept in --artifact-dir"
    );
    println!(
        "          --out FILE              results file (default results/instr-only/<date>-<host>-<sha>.json)"
    );
    println!("          --side L=DIR[,tr=PATH]  twice (reference, candidate): run two kept builds");
    println!("                                  in turns, N+1 times each, the starting side");
    println!("                                  alternating; first run dropped; every pass saved");
    println!("                                  with each side's least and median; exit 1 when a");
    println!("                                  pass failed (failed_candidate / failed_reference)");
    println!("          --passes N              measured passes per side with --side");
    println!("          --swap-slots            stage the reference in s1/, the candidate in s0/");
    println!(
        "    comparator artifacts (runners with `cache = true`) are kept in <workspace>/{}",
        crate::artifact_cache::DIR
    );
    println!("    keyed by source sha256 + compiler version line + compile command; each run");
    println!(
        "    first drops entries of its cells under outgrown keys, then recompiles one cached"
    );
    println!("    cell (seeded) per runner and drops that runner's entries on a digest mismatch");
    println!();
    println!(
        "    compare <base> <cur>          machine regression verdict (artifact_bytes hard gate +"
    );
    println!(
        "                                  noise-aware run_ms); exit 1 on unjustified regression"
    );
    println!(
        "        --allow-artifact-delta c:r  justify intended per-case artifact_bytes change(s)"
    );
    println!();
    println!(
        "    score <result.json>           per-category weighted geomean of torajs / comparator"
    );
    println!(
        "                                  run_ms, sourced from bench/categories.toml (catches"
    );
    println!("                                  category-coverage drift; flags unmapped cases)");
    println!();
    println!("    --help, -h                    print this help");
}
