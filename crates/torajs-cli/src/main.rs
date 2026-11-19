#[cfg(test)]
mod accessor_override_check_tests;
#[cfg(test)]
mod any_block_receiving_ir_tests;
#[cfg(test)]
mod any_callee_twin_tests;
mod builtin_units;
#[cfg(test)]
mod catch_infer_ir_tests;
mod check_desugar;
#[cfg(test)]
mod closure_fn_param_store_tests;
#[cfg(test)]
mod closure_narrow_tests;
mod cmd_bench;
mod cmd_build;
mod cmd_build_deny;
mod cmd_build_dispatch_judge;
mod cmd_build_dispatch_judge_buffer_world;
mod cmd_build_dispatch_judge_callee;
#[cfg(test)]
mod cmd_build_dispatch_judge_census;
#[cfg(test)]
mod cmd_build_dispatch_judge_census_parse;
mod cmd_build_dispatch_judge_code_entry;
#[cfg(test)]
mod cmd_build_dispatch_judge_code_entry_tests;
mod cmd_build_dispatch_judge_code_roads;
mod cmd_build_dispatch_judge_coerce_defs;
mod cmd_build_dispatch_judge_coerce_hooks;
#[cfg(test)]
mod cmd_build_dispatch_judge_coerce_hooks_tests;
mod cmd_build_dispatch_judge_coerce_inert;
mod cmd_build_dispatch_judge_coerce_roles;
#[cfg(test)]
mod cmd_build_dispatch_judge_coerce_roles_tests;
mod cmd_build_dispatch_judge_ctor_reach;
#[cfg(test)]
mod cmd_build_dispatch_judge_ctor_reach_tests;
mod cmd_build_dispatch_judge_ctor_uses;
#[cfg(test)]
mod cmd_build_dispatch_judge_ctor_uses_tests;
mod cmd_build_dispatch_judge_ctor_walk;
mod cmd_build_dispatch_judge_match_symbol;
mod cmd_build_dispatch_judge_ns_static;
mod cmd_build_dispatch_judge_obj_world;
mod cmd_build_dispatch_judge_regexp_escape;
mod cmd_build_dispatch_judge_regexp_unseen;
#[cfg(test)]
mod cmd_build_dispatch_judge_regexp_unseen_tests;
mod cmd_build_dispatch_judge_regexp_world;
mod cmd_build_dispatch_judge_scan;
mod cmd_build_dispatch_judge_synth_error;
mod cmd_build_dispatch_judge_unit;
mod cmd_build_dispatch_stubs;
mod cmd_build_elide;
mod cmd_build_elide_class;
mod cmd_build_extern_relocs;
mod cmd_build_glue;
mod cmd_build_glue_win64;
mod cmd_build_glue_x86;
mod cmd_build_guarded_stubs;
mod cmd_build_help;
mod cmd_build_link_config;
mod cmd_build_lower;
mod cmd_build_prune;
mod cmd_build_reach_why;
mod cmd_build_regex_entries;
mod cmd_build_ssa_string_registries;
mod cmd_build_synthesize;
mod cmd_build_twin_rows;
mod cmd_build_twin_rows_judge;
#[cfg(test)]
mod cmd_build_twin_rows_tests;
mod cmd_build_units;
mod cmd_build_value_escape;
mod cmd_build_value_escape_slots;
#[cfg(test)]
mod cmd_build_value_escape_tests;
mod cmd_cache;
mod cmd_check;
mod cmd_debug;
mod cmd_debug_unit;
mod cmd_debug_unit_diff;
mod cmd_doc;
mod cmd_fmt;
mod cmd_lint;
mod cmd_print_targets;
mod cmd_run;
#[cfg(all(target_arch = "aarch64", target_vendor = "apple"))]
mod cmd_run_inproc;
mod cmd_test;
mod cmd_test_files;
mod cmd_watch;
mod conditions_arg;
#[cfg(test)]
mod dynamic_code_ctor_tests;
#[cfg(test)]
mod fnexpr_this_escape_tests;
#[cfg(test)]
mod fnexpr_this_misrouted_tests;
#[cfg(test)]
mod generator_twin_join_check_tests;
mod jsx_base;
mod lsp;
mod lsp_bench;
#[cfg(test)]
mod objlit_any_twin_tests;
#[cfg(test)]
mod objlit_argv_accessor_tests;
#[cfg(test)]
mod pin_facts_lower_tests;
mod repl;
#[cfg(all(target_arch = "aarch64", target_vendor = "apple"))]
mod rtlinked;
mod runtime_image;
mod stage_pipeline;
#[cfg(test)]
mod str_split_ir_tests;
mod target_cpu;
mod test_pattern_arg;
mod usage;
mod util;
#[cfg(all(test, unix))]
mod util_write_exec_tests;
#[cfg(test)]
mod value_class_census_tests;
#[cfg(test)]
mod value_class_lower_tests;
mod watch_set;
mod watch_sys;
#[cfg(test)]
mod widen_ret_tests;
#[cfg(test)]
mod x86_64_build_tests;

use std::{env, process::ExitCode};

use torajs_core::ssa;

use cmd_cache::run_cache_subcmd;
use cmd_debug::run_debug;
use cmd_fmt::run_fmt;
use cmd_lint::run_lint;
use stage_pipeline::{Stage, run_pipeline};
use usage::print_usage;

const VERSION: &str = env!("CARGO_PKG_VERSION");

fn main() -> ExitCode {
    // Compact panic hook — strips backtrace + thread-name noise and
    // prints a single `not yet supported: <msg>` line so callers can
    // classify the failure cleanly. The bench harness and test262
    // runner both look at the first stderr line; the longer multi-
    // line default hook splits the diagnostic across the panic
    // location and the "note: run with RUST_BACKTRACE" footer.
    std::panic::set_hook(Box::new(|info| {
        let payload = info.payload();
        let msg = if let Some(s) = payload.downcast_ref::<&str>() {
            (*s).to_string()
        } else if let Some(s) = payload.downcast_ref::<String>() {
            s.clone()
        } else {
            "tr panicked".to_string()
        };
        eprintln!("not yet supported: {msg}");
    }));

    let args: Vec<String> = env::args().skip(1).collect();
    let cmd = args.first().map(String::as_str);

    match cmd {
        Some("--version") | Some("-V") => {
            println!("tr {VERSION}");
            ExitCode::SUCCESS
        }
        Some("--print-targets") => cmd_print_targets::run(),
        None | Some("--help") | Some("-h") => {
            print_usage();
            ExitCode::SUCCESS
        }
        Some("tokenize") => run_pipeline(args.get(1), Stage::Tokenize),
        Some("parse") => run_pipeline(args.get(1), Stage::Parse),
        Some("check") => cmd_check::run(&args[1..]),
        Some("ssa") => run_pipeline(args.get(1), Stage::Ssa),
        // `tr run` compiles unconditionally and runs the program (in
        // process on arm64 macOS, a temp binary elsewhere)
        // (no memoization — the `~/.torajs/cache` run-cache described
        // here historically was never wired into this path; `tr cache`
        // subcommands manage the directory for a future revival).
        // `jit` is kept as a back-compat alias.
        // Pipeline: codegen → torajs-obj → torajs-link (in-house toolchain).
        Some("run") | Some("jit") => cmd_run::run(&args[1..]),
        Some("build") => cmd_build::run(&args[1..]),
        Some("watch") => cmd_watch::run(&args[1..]),
        // one run of `tr watch`: build, report the imported files, exec
        Some("__watch-child") => cmd_watch::child(&args[1..]),
        Some("test") => cmd_test::run(&args[1..]),
        Some("bench") => cmd_bench::run(&args[1..]),
        // one document's diagnostics for `tr lsp`, made apart from the server
        Some(lsp::isolate::COMMAND) => lsp::isolate::serve(&args[1..]),
        Some("lsp") => match lsp::run() {
            Ok(()) => ExitCode::SUCCESS,
            Err(e) => {
                eprintln!("lsp error: {e}");
                ExitCode::from(1)
            }
        },
        Some("lsp-bench") => match env::current_exe() {
            Ok(p) => lsp_bench::run(&p),
            Err(e) => {
                eprintln!("lsp-bench: cannot locate self exe: {e}");
                ExitCode::from(1)
            }
        },
        Some("repl") => repl::run(),
        Some("debug") => run_debug(&args[1..]),
        Some("doc") => cmd_doc::run(&args[1..]),
        Some("fmt") => run_fmt(&args[1..]),
        Some("lint") => run_lint(&args[1..]),
        Some("ssa-demo") => {
            ssa::demo_fib40().print();
            ExitCode::SUCCESS
        }
        Some("cache") => run_cache_subcmd(&args[1..]),
        Some(other) => {
            eprintln!("error: unknown command `{other}`");
            print_usage();
            ExitCode::from(2)
        }
    }
}
