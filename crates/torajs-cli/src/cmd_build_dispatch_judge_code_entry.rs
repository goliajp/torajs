//! Whether the program can reach the point that refuses to compile a
//! source string at run time (HostEnsureCanCompileStrings, ECMA-262
//! §19.2.1.2): the eval function or the Function constructor as a
//! value, or a function's `constructor` (§20.2.3.4), which is the
//! Function constructor or one of the generator, async and async
//! generator function constructors. A diagnostic reading only
//! (`TORAJS_DISPATCH_JUDGE_DIAG`): it decides no stub. Its counts over
//! the bench, fixture and test262 programs size the step that links a
//! compiler into the products that reach it.

use torajs_core::ssa::Operand;

use crate::cmd_build_dispatch_judge_callee::CalleeFacts;
use crate::cmd_build_dispatch_judge_ctor_reach::OPEN_READERS;

/// The builtin tag of the Function constructor.
const FUNCTION_TAG: i64 = 13;

/// The first call the scan saw that can hand out a road to the point.
#[derive(Default)]
pub(crate) struct CodeEntry(Option<String>);

impl CodeEntry {
    /// Observe a call of `name`, with `args`, to the callee `facts`
    /// describes: the global object or the eval function as a value,
    /// a builtin constructor cell whose tag is Function's or not a
    /// constant, or a function's `constructor` read.
    pub(crate) fn observe(&mut self, name: &str, facts: &CalleeFacts, args: &[Operand]) {
        if self.0.is_none()
            && (facts.ctor_handout.hands_out(args, |t| t == FUNCTION_TAG)
                || OPEN_READERS.contains(&name))
        {
            self.0 = Some(name.to_string());
        }
    }

    /// The reading: `yes` (with the first road), `unknown` when a
    /// fallback trigger hides what reaches the any world, else `no`.
    pub(crate) fn report(&self, fallback: bool) -> String {
        match (&self.0, fallback) {
            (Some(road), _) => format!("yes via={road}"),
            (None, true) => "unknown".to_string(),
            (None, false) => "no".to_string(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::CodeEntry;
    use crate::cmd_build_dispatch_judge_regexp_world::CtorHandout;
    use torajs_core::ssa::Operand;

    fn facts(name: &str) -> crate::cmd_build_dispatch_judge_callee::CalleeFacts {
        crate::cmd_build_dispatch_judge_callee::CalleeFacts::of(name)
    }

    #[test]
    fn a_function_ctor_cell_or_a_constructor_read_reaches_the_point() {
        for (name, args) in [
            ("__torajs_builtin_ctor_value", vec![Operand::ConstI64(13)]),
            ("__torajs_global_eval_value", vec![]),
            ("__torajs_globalthis_object", vec![]),
            ("__torajs_closure_ctor_value", vec![]),
        ] {
            let mut e = CodeEntry::default();
            e.observe(name, &facts(name), &args);
            assert!(e.report(false).starts_with("yes"), "{name}");
        }
        assert!(matches!(
            CtorHandout::of("__torajs_any_call"),
            CtorHandout::Never
        ));
    }

    #[test]
    fn another_builtin_cell_does_not() {
        let mut e = CodeEntry::default();
        let name = "__torajs_builtin_ctor_value";
        e.observe(name, &facts(name), &[Operand::ConstI64(14)]);
        e.observe("__torajs_any_call", &facts("__torajs_any_call"), &[]);
        assert_eq!(e.report(false), "no");
        assert_eq!(e.report(true), "unknown");
    }
}
