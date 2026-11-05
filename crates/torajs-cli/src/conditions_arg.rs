//! `--conditions`, the package `exports` / `imports` conditions `tr
//! build`, `tr run` and `tr check` match besides the target profile's
//! own, spelled as Bun spells it: `--conditions=<name>` or
//! `--conditions <name>`, given once per condition. A value is one
//! condition name taken whole (Bun does not split `a,b` either), and
//! the conditions a command line adds are matched alongside the
//! defaults, never in place of them.

use torajs_target::Profile;

/// The condition the `--conditions` flag at `args[*i]` names, with
/// `*i` moved past what was read; `None` (and `*i` untouched) when
/// `args[*i]` is not that flag.
pub(crate) fn take_condition(args: &[String], i: &mut usize) -> Option<Result<String, String>> {
    let arg = args.get(*i)?.as_str();
    let name = if arg == "--conditions" {
        *i += 1;
        args.get(*i).map(String::as_str)
    } else {
        Some(arg.strip_prefix("--conditions=")?)
    };
    *i += 1;
    Some(match name {
        Some(name) if !name.is_empty() => Ok(name.to_string()),
        _ => Err("`--conditions` requires a condition name".to_string()),
    })
}

/// The default conditions of `profile` followed by the ones the
/// command line added.
pub(crate) fn with_defaults(profile: Profile, added: &[String]) -> Vec<&str> {
    let mut all = profile.conditions().to_vec();
    all.extend(added.iter().map(String::as_str));
    all
}

#[cfg(test)]
mod tests {
    use super::*;
    use torajs_core::modules::DEFAULT_CONDITIONS;

    fn args(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn both_spellings_and_their_end_positions() {
        let a = args(&["--conditions=dev", "--conditions", "prod", "x.ts"]);
        let mut i = 0;
        assert_eq!(take_condition(&a, &mut i), Some(Ok("dev".into())));
        assert_eq!(i, 1);
        assert_eq!(take_condition(&a, &mut i), Some(Ok("prod".into())));
        assert_eq!(i, 3);
        assert_eq!(take_condition(&a, &mut i), None);
        assert_eq!(i, 3);
    }

    #[test]
    fn a_comma_is_part_of_the_name() {
        let a = args(&["--conditions=a,b"]);
        assert_eq!(take_condition(&a, &mut 0), Some(Ok("a,b".into())));
    }

    #[test]
    fn a_missing_or_empty_name_is_an_error() {
        for a in [args(&["--conditions"]), args(&["--conditions="])] {
            assert!(matches!(take_condition(&a, &mut 0), Some(Err(_))));
        }
        // a lookalike flag is not this one
        assert_eq!(take_condition(&args(&["--conditionsx"]), &mut 0), None);
    }

    #[test]
    fn added_conditions_follow_the_defaults() {
        let added = args(&["dev", "node"]);
        let all = with_defaults(Profile::Native, &added);
        assert_eq!(&all[..DEFAULT_CONDITIONS.len()], DEFAULT_CONDITIONS);
        assert_eq!(&all[DEFAULT_CONDITIONS.len()..], ["dev", "node"]);
    }

    #[test]
    fn native_defaults_are_the_resolver_defaults() {
        assert_eq!(Profile::Native.conditions(), DEFAULT_CONDITIONS);
    }

    #[test]
    fn freestanding_defaults_leave_node_out() {
        let added = args(&["browser"]);
        let all = with_defaults(Profile::Freestanding, &added);
        assert_eq!(all, ["torajs", "import", "module-sync", "browser"]);
    }
}
