use crate::VERSION;

pub(crate) fn print_usage() {
    println!("tr {VERSION}");
    println!();
    println!("USAGE:");
    println!("    tr <COMMAND> <file|->");
    println!();
    println!("COMMANDS:");
    println!("    run [--conditions <name>]... [--deny-net] <file> [args]...");
    println!("                         AOT-compile and execute");
    println!(
        "                         --conditions <name>: also match this package exports / imports"
    );
    println!(
        "                         condition; repeat for more, also spelled --conditions=<name>"
    );
    println!(
        "                         --deny-net: no network access, fetch rejects with NotCapable"
    );
    println!("    watch [--conditions <name>]... [--deny-net] <file> [args]...");
    println!(
        "                         as run, and again whenever the file or a local module it imports"
    );
    println!(
        "                         changes: the running program gets SIGTERM (SIGKILL after 300 ms),"
    );
    println!(
        "                         `tr watch: <file> changed, restarting` goes to stderr; a failed"
    );
    println!(
        "                         build, or a program that exits by itself, waits for the next"
    );
    println!(
        "                         change; only the program's own process is stopped, not processes"
    );
    println!("                         it started; SIGINT / SIGTERM stop both and exit 130 / 143");
    println!("    jit <file>           alias for `run` (back-compat)");
    println!("    tokenize <file>      print the token stream");
    println!("    parse <file>         print the parsed AST");
    println!("    check [--target <triple>] [--conditions <name>]... <file>");
    println!("                         type-check, exit nonzero on error");
    println!(
        "                         --target <triple>: check for that target, planned ones too (default: the host's)"
    );
    println!("                         --conditions <name>: as for run");
    println!("    ssa <file>           print the SSA IR of the first lowering; `build` and `run`");
    println!("                         lower again with the shells a run-time address lookup");
    println!("                         asks for, so their module can differ from this one");
    println!("    build <in> -o <out> [--target <triple>] [--conditions <name>]... [--deny-net]");
    println!("                         AOT-compile via in-house aarch64 toolchain → native binary");
    println!(
        "                         --target <triple>: link for that target (default: the host's)"
    );
    println!(
        "                         --target-cpu <name>: the arm64 core (see `tr build --help`)"
    );
    println!("                         --conditions <name>, --deny-net: as for run");
    println!(
        "    test [--test-only] [--test-name-pattern <re>] [--test-skip-pattern <re>] [path]..."
    );
    println!("                         build and run each test file (node:test), spec reporter");
    println!(
        "                         a directory, or the current one when none is given, is searched"
    );
    println!("                         for Node's default patterns (*.test.ts, test/**/*.js, ...)");
    println!("                         --test-only: run only the tests marked `only`");
    println!(
        "                         --test-name-pattern <re>: run only the tests it matches (repeatable)"
    );
    println!("                         --test-skip-pattern <re>: leave out the tests it matches");
    println!(
        "    bench [path]...      build and run each bench file (`bench` from tr:bench, as vitest's)"
    );
    println!(
        "                         and print each benchmark's figures; *.bench.ts, *.benchmark.ts, ..."
    );
    println!("                         each sample includes one clock read: compare within tr");
    println!("    doc [--json | --lint] [<file|dir>]...");
    println!("                         print the documentation of a module's exports");
    println!(
        "                         a directory, or the current one when none is given, is read as a"
    );
    println!("                         package: its exports entries, else main, else index.ts");
    println!("                         types print as written, else as the checker infers them");
    println!("                         export * from is followed by the names it passes on");
    println!("                         --json: one JSON document instead of text");
    println!("                         --lint: check the exported API as deno doc --lint does");
    println!("    ssa-demo             print a hand-built SSA fib40 (P3.5 step 1 leftover)");
    println!("    lsp                  speak Language Server Protocol over stdio");
    println!("    lsp-bench            measure LSP latency on a synthetic 1K-line fixture");
    println!(
        "    repl                 launch interactive evaluator (history at ~/.torajs/repl_history)"
    );
    println!(
        "    debug <file>         compile with DWARF + drop into lldb (set breakpoints, step, inspect)"
    );
    println!(
        "    fmt <file> [--write] reformat source to tr's canonical style (stdout, or in-place with --write)"
    );
    println!(
        "    lint <file> [--deny] surface 5 lint warnings (unused-let, dead-code-after-return, unreachable-catch, shadowed-let, unused-import); --deny exits non-zero on any warning"
    );
    println!("    cache size           print ~/.torajs/cache size");
    println!(
        "    cache clean [--max-mb N]  LRU-prune ~/.torajs/cache to under N MB (default 2048)"
    );
    println!();
    println!("    --version, -V        print version");
    println!("    --print-targets      list the target triples, their profile and status");
    println!("    --help, -h           print this help");
    println!();
    println!("Use `-` as the file to read from stdin.");
    println!();
    println!("ENVIRONMENT:");
    println!("    TORAJS_RUN_SPAWN=1   tr run: start the program as a child executable instead of");
    println!("                         running it inside tr (the arm64 macOS default)");
}
