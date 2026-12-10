//! A bare function of no static origin crossing into a slot of fn
//! objects raises when it has none, so the function it sits in may
//! throw: its callers check after the call.

use super::lower;
use torajs_core::ssa::{GlobalTarget, InstKind, Module, RuntimeStatic};

/// Whether every call `caller` makes to `callee` is followed by a read
/// of the pending-throw flag; None when it makes no such call.
fn checked_after(m: &Module, caller: &str, callee: &str) -> Option<bool> {
    let f = (m.funcs.iter())
        .find(|f| f.name == caller)
        .expect("caller lowered");
    let mut seen = None;
    for b in &f.blocks {
        for (at, i) in b.insts.iter().enumerate() {
            let InstKind::Call(fid, _) = &i.kind else {
                continue;
            };
            if m.funcs[fid.0 as usize].name != callee {
                continue;
            }
            let read = matches!(
                b.insts.get(at + 1).map(|n| &n.kind),
                Some(InstKind::GlobalRef(GlobalTarget::Runtime(
                    RuntimeStatic::ThrowActive
                )))
            );
            seen = Some(seen.unwrap_or(true) && read);
        }
    }
    seen
}

const SRC: &str = r#"
type F = (x: number) => number
function inc(x: number): number { return x + 1 }
function id(f: F): F { return f }
function k(o?: F): boolean { const h = o ?? id(inc); return h === o }
function ap(f: F): number { return 0 }
function k2(): number { return ap(id(inc)) }
function plain(): number { return inc(1) }
function use(): boolean { return k((x) => x * 3) && ap((x) => x) === 0 && k2() === 0 && plain() === 2 }
console.log(use())
"#;

#[test]
fn a_join_arm_found_at_run_time_may_throw() {
    assert_eq!(checked_after(&lower(SRC), "use", "k"), Some(true));
}

#[test]
fn an_argument_found_at_run_time_may_throw() {
    assert_eq!(checked_after(&lower(SRC), "use", "k2"), Some(true));
}

#[test]
fn a_call_that_cannot_raise_is_not_checked() {
    assert_eq!(checked_after(&lower(SRC), "use", "plain"), Some(false));
}
