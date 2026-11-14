//! `tr run` — AOT, no cache. Mirrors `cmd_build`'s codegen and link
//! path, then executes the program.
//!
//! On an arm64 macOS host the program is linked against the prelinked
//! runtime image and runs inside the tr process (cmd_run_inproc.rs).
//! Anywhere else, or with `TORAJS_RUN_SPAWN=1`, it is linked like
//! `tr build`, written to a unique temp file and started as a child.
//!
//! Either way the program sees the same process: stdio is tr's, its
//! `argv[0]` is the script's real path (`process.argv[1]`, as bun
//! gives it), and its exit is tr's exit — the status it returns,
//! or the signal that kills it (a spawned child's signal is raised
//! again in tr, so a caller's wait sees the signal, never 128 + n).

use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Stdio};

use crate::cmd_build_link_config::build_link_config;
use crate::cmd_build_lower::{Front, lower_to_ssa};
use crate::runtime_image::TORAJS_RUNTIME_IMAGE;
use crate::util::rand_suffix;
use torajs_codegen::isa::{Arm64, Isa};
use torajs_core::ssa::Module;
use torajs_link::format::{MachO, ObjectFormat};
use torajs_link::phase_timer::PhaseTimer;
use torajs_target::CapabilitySet;

pub(crate) fn run(args: &[String]) -> ExitCode {
    let (conditions, deny, path, argv) = match parse_args(args) {
        Ok(split) => split,
        Err(e) => {
            eprintln!("error: {e}");
            return ExitCode::from(2);
        }
    };

    let ssa_module = match lower_and_optimize(&conditions, path, None) {
        Ok(m) => m,
        Err(code) => return code,
    };

    let script = match script_path(path) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("error: {path}: {e}");
            return ExitCode::from(1);
        }
    };

    // the loader places only a Mach-O image, so only a tr that is
    // itself an arm64 macOS process runs the program in process
    #[cfg(all(target_arch = "aarch64", target_vendor = "apple"))]
    if std::env::var_os("TORAJS_RUN_SPAWN").is_none_or(|v| v != "1") {
        return crate::cmd_run_inproc::run(&ssa_module, deny, &script, argv);
    }

    let target_path = temp_binary_path();
    if let Err(code) = link_binary(&ssa_module, deny, &target_path) {
        return code;
    }

    let mut cmd = Command::new(&target_path);
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        cmd.arg0(&script);
    }
    #[cfg(not(unix))]
    let _ = &script;
    let status = cmd
        .args(argv)
        .stdin(Stdio::inherit())
        .stdout(Stdio::inherit())
        .stderr(Stdio::inherit())
        .status();

    let _ = std::fs::remove_file(&target_path);

    match status {
        Ok(s) => {
            if let Some(code) = s.code() {
                ExitCode::from(code.clamp(0, 255) as u8)
            } else {
                #[cfg(unix)]
                {
                    use std::os::unix::process::ExitStatusExt;
                    if let Some(sig) = s.signal() {
                        return die_by(sig);
                    }
                }
                ExitCode::from(1)
            }
        }
        Err(e) => {
            eprintln!("exec {}: {e}", target_path.display());
            ExitCode::from(1)
        }
    }
}

/// The path the program sees as its script: the file's real path, as
/// bun gives it in `process.argv[1]`, or `-` when the source is stdin.
pub(crate) fn script_path(path: &str) -> std::io::Result<String> {
    if path == "-" {
        return Ok(path.to_string());
    }
    let real = std::fs::canonicalize(path)?;
    Ok(real.to_string_lossy().into_owned())
}

/// End tr by `sig`, the signal that killed the spawned program, so the
/// caller's wait reports a signal death as it would for the program
/// itself or for an in-process run. Returns only if the signal does
/// not end tr (it is blocked), with the shell's 128 + n.
#[cfg(unix)]
fn die_by(sig: i32) -> ExitCode {
    use std::ffi::c_int;
    const SIG_DFL: usize = 0;
    // kill and getpid rather than raise: tr binds both already, and
    // every symbol tr binds costs a libSystem search at each launch
    unsafe extern "C" {
        fn signal(sig: c_int, handler: usize) -> usize;
        fn kill(pid: c_int, sig: c_int) -> c_int;
        fn getpid() -> c_int;
    }
    // SAFETY: restoring the default action and signalling this process
    // have no memory preconditions
    unsafe {
        signal(sig, SIG_DFL);
        kill(getpid(), sig);
    }
    ExitCode::from((128 + sig).clamp(0, 255) as u8)
}

/// `tr run`'s arguments, split, with the capabilities left out checked
/// against what the link can leave out.
pub(crate) fn parse_args(args: &[String]) -> Result<RunArgs<'_>, String> {
    split_args(args).and_then(|s| crate::cmd_build_deny::link_passes_on(s.1).map(|()| s))
}

/// A fresh path for a run's binary: unique per run, so a binary never
/// overwrites one the kernel still holds a signature for.
pub(crate) fn temp_binary_path() -> PathBuf {
    let (pid, rand) = (std::process::id(), rand_suffix());
    std::env::temp_dir().join(format!("torajs-run-new-{pid}-{rand}"))
}

/// Compile `path` and write the executable to `target_path`; `deps`
/// as for `lower_to_ssa`. A failure has printed its diagnostic.
pub(crate) fn build_binary(
    conditions: &[String],
    deny: CapabilitySet,
    path: &str,
    target_path: &Path,
    deps: Option<&mut Vec<PathBuf>>,
) -> Result<(), ExitCode> {
    let ssa_module = lower_and_optimize(conditions, path, deps)?;
    link_binary(&ssa_module, deny, target_path)
}

/// Lower `path` for this host and run the mid-end over it, ticking the
/// phases `TORAJS_TIME_PHASES` reports; `deps` as for `lower_to_ssa`.
fn lower_and_optimize(
    conditions: &[String],
    path: &str,
    deps: Option<&mut Vec<PathBuf>>,
) -> Result<Module, ExitCode> {
    // a run executes on this machine, a native host
    let conditions =
        crate::conditions_arg::with_defaults(torajs_target::Profile::Native, conditions);
    let front = Front {
        target: None,
        conditions: &conditions,
        jsx: crate::jsx_base::jsx_base(crate::jsx_base::Command::Run),
        test_patterns: &Default::default(),
        error_unit: crate::builtin_units::error_for_host(),
    };
    let darwin = torajs_target::Target::parse("aarch64-apple-darwin").expect("an implemented row");
    let facts = crate::target_cpu::facts(Arm64::FACTS, darwin, None)
        .expect("no core named, so the target decides");
    let mut t = PhaseTimer::start(0);
    let mut ssa_module = lower_to_ssa(path, &front, facts, deps)?;
    t.tick("lower_to_ssa");
    crate::cmd_build_prune::prune_unreachable(&mut ssa_module);
    t.tick("pre_egraph_prune");

    // Phase 0 step 8b — egraph mid-end pass. Honors TORAJS_EGRAPH_OFF=1.
    let mut ssa_module = torajs_egraph::transform_module(ssa_module);
    t.tick("egraph");
    crate::cmd_build_prune::prune_after_egraph(&mut ssa_module);
    t.tick("post_egraph_prune");
    Ok(ssa_module)
}

/// Link the lowered program as `tr build` would and write it to
/// `target_path` as an executable. A failure has printed its diagnostic.
fn link_binary(
    ssa_module: &Module,
    deny: CapabilitySet,
    target_path: &Path,
) -> Result<(), ExitCode> {
    // the same link as `tr build`: unreachable runtime members are
    // stripped, so a run copies, relocates and signs only what the
    // program reaches; runtime member symbols are not written (crash
    // triage builds with `tr build --no-strip`)
    let cfg = build_link_config::<MachO, Arm64>(
        MachO::ARM64,
        ssa_module,
        TORAJS_RUNTIME_IMAGE,
        true,
        true,
        deny,
    );

    let bytes = match MachO::link_for_exit(cfg) {
        Ok(b) => b,
        Err(e) => {
            eprintln!("link error: {e:?}");
            return Err(ExitCode::from(1));
        }
    };

    if let Err(e) = std::fs::write(target_path, &bytes) {
        eprintln!("write error: {e}");
        return Err(ExitCode::from(1));
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mut perms = match std::fs::metadata(target_path) {
            Ok(m) => m.permissions(),
            Err(e) => {
                eprintln!("stat error: {e}");
                let _ = std::fs::remove_file(target_path);
                return Err(ExitCode::from(1));
            }
        };
        perms.set_mode(0o755);
        if let Err(e) = std::fs::set_permissions(target_path, perms) {
            eprintln!("chmod error: {e}");
            let _ = std::fs::remove_file(target_path);
            return Err(ExitCode::from(1));
        }
    }
    Ok(())
}

pub(crate) type RunArgs<'a> = (Vec<String>, CapabilitySet, &'a str, &'a [String]);

/// `tr run`'s own arguments: the `--conditions` and `--deny-net` flags,
/// which go before the file, and the file. What follows the file is
/// the program's own argv and passes through as written.
fn split_args(args: &[String]) -> Result<RunArgs<'_>, String> {
    let mut conditions: Vec<String> = Vec::new();
    let mut deny = CapabilitySet::empty();
    let mut i = 0;
    loop {
        if crate::cmd_build_deny::take_deny(args, &mut i, &mut deny) {
            continue;
        }
        match crate::conditions_arg::take_condition(args, &mut i) {
            Some(name) => conditions.push(name?),
            None => break,
        }
    }
    let path = args
        .get(i)
        .ok_or("missing file argument (use `-` for stdin)")?;
    Ok((conditions, deny, path.as_str(), &args[i + 1..]))
}

#[cfg(test)]
mod tests {
    use super::split_args;

    fn args(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| s.to_string()).collect()
    }

    // a `--conditions` after the file is the program's, not tr's
    #[test]
    fn flags_after_the_file_reach_the_program() {
        let a = args(&["--conditions=dev", "f.ts", "--conditions", "x"]);
        let (conditions, deny, path, argv) = split_args(&a).unwrap();
        assert_eq!(conditions, ["dev"]);
        assert!(deny.is_empty());
        assert_eq!(path, "f.ts");
        assert_eq!(argv, ["--conditions", "x"]);
    }

    // `--deny-net` before the file is tr's, after it the program's
    #[test]
    fn deny_net_before_the_file_is_taken() {
        let a = args(&["--deny-net", "--conditions=dev", "f.ts", "--deny-net"]);
        let (conditions, deny, path, argv) = split_args(&a).unwrap();
        assert_eq!(conditions, ["dev"]);
        assert_eq!(deny, crate::cmd_build_deny::DENY_NET);
        assert_eq!(path, "f.ts");
        assert_eq!(argv, ["--deny-net"]);
    }

    #[test]
    fn a_missing_file_or_condition_name_is_an_error() {
        assert!(split_args(&args(&["--conditions", "dev"])).is_err());
        assert!(split_args(&args(&["--conditions"])).is_err());
    }
}
