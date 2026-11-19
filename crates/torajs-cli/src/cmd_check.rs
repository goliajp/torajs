//! `tr check` — type-check without generating code. Checking needs no
//! backend, so `--target` takes any triple torajs knows of, planned
//! ones included; the target's profile decides which package
//! conditions imports resolve under.

use std::process::ExitCode;

use torajs_target::{Profile, TABLE, TargetSpec};

use crate::stage_pipeline::{Stage, run_pipeline_with};

pub(crate) mod print_modules;

pub(crate) fn run(args: &[String]) -> ExitCode {
    if matches!(
        args.first().map(String::as_str),
        Some("--help") | Some("-h")
    ) {
        print_help();
        return ExitCode::SUCCESS;
    }
    let parsed = match parse(args) {
        Ok(p) => p,
        Err(e) => {
            eprintln!("error: {e}");
            return ExitCode::from(2);
        }
    };
    // every host tr runs on is a native one, implemented or not
    let profile = parsed.target.map_or(Profile::Native, |t| t.profile);
    let conditions = crate::conditions_arg::with_defaults(profile, &parsed.conditions);
    let stage = if parsed.print_modules {
        Stage::Modules
    } else {
        Stage::Check
    };
    run_pipeline_with(Some(parsed.input), stage, parsed.target, &conditions)
}

fn print_help() {
    println!("tr check — type-check, exit nonzero on error");
    println!();
    println!(
        "USAGE: tr check [--target <triple>] [--conditions <name>]... [--print-modules] <input.ts>"
    );
    println!();
    println!("  --print-modules  print the program's module records and stop: the");
    println!("               imports are resolved, nothing is type-checked");
    println!("  --target     check as a program for this triple (default: native);");
    println!("               any triple `tr --print-targets` lists, planned ones too");
    println!("  --conditions a package exports / imports condition to match besides");
    println!(
        "               the target profile's defaults (native: {});",
        Profile::Native.conditions().join(", ")
    );
    println!("               repeat for more, also as --conditions=<name>");
}

#[derive(Debug, PartialEq)]
struct Check<'a> {
    /// The target `--target` names; without one, the host.
    target: Option<&'static TargetSpec>,
    conditions: Vec<String>,
    input: &'a str,
    print_modules: bool,
}

fn parse(args: &[String]) -> Result<Check<'_>, String> {
    let mut input: Option<&str> = None;
    let mut target: Option<&str> = None;
    let mut conditions = Vec::new();
    let mut print_modules = false;
    let mut i = 0;
    while i < args.len() {
        if let Some(name) = crate::conditions_arg::take_condition(args, &mut i) {
            conditions.push(name?);
            continue;
        }
        match args[i].as_str() {
            "--target" => {
                i += 1;
                let triple = args.get(i).ok_or("`--target` requires a triple")?;
                target = Some(triple.as_str());
            }
            "--print-modules" => print_modules = true,
            other if (other == "-" || !other.starts_with('-')) && input.is_none() => {
                input = Some(other);
            }
            other => return Err(format!("unexpected argument `{other}`")),
        }
        i += 1;
    }
    let input = input.ok_or("missing file argument (use `-` for stdin)")?;
    let target = target
        .map(|triple| {
            TargetSpec::lookup(triple).ok_or_else(|| {
                let known: Vec<&str> = TABLE.iter().map(|s| s.triple).collect();
                format!("`{triple}`: unknown target (known: {})", known.join(", "))
            })
        })
        .transpose()?;
    Ok(Check {
        target,
        conditions,
        input,
        print_modules,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn no_flags_checks_as_native() {
        let a = args(&["x.ts"]);
        let c = parse(&a).unwrap();
        assert_eq!((c.target, c.input), (None, "x.ts"));
        assert!(c.conditions.is_empty());
    }

    #[test]
    fn a_planned_triple_is_accepted() {
        let a = args(&["--target", "wasm32-unknown-unknown", "x.ts"]);
        let t = parse(&a).unwrap().target.unwrap();
        assert_eq!(t.profile, Profile::Freestanding);
        let a = args(&["x.ts", "--target", "wasm32-wasip2"]);
        let t = parse(&a).unwrap().target.unwrap();
        assert_eq!((t.triple, t.profile), ("wasm32-wasip2", Profile::Wasi));
    }

    #[test]
    fn conditions_and_stdin_input() {
        let a = args(&["--conditions=browser", "-", "--conditions", "dev"]);
        let c = parse(&a).unwrap();
        assert_eq!(c.input, "-");
        assert_eq!(c.conditions, ["browser", "dev"]);
        assert!(!c.print_modules);
        let a = args(&["--print-modules", "x.ts"]);
        assert!(parse(&a).unwrap().print_modules);
    }

    #[test]
    fn an_unknown_triple_names_the_supported_ones() {
        let e = parse(&args(&["--target", "nope", "x.ts"])).unwrap_err();
        assert!(e.starts_with("`nope`: unknown target (known: "), "{e}");
    }

    #[test]
    fn malformed_command_lines_are_errors() {
        for a in [
            args(&["--target"]),
            args(&["x.ts", "y.ts"]),
            args(&["--frobnicate", "x.ts"]),
            args(&["--conditions"]),
            args(&[]),
        ] {
            assert!(parse(&a).is_err(), "{a:?}");
        }
    }
}
