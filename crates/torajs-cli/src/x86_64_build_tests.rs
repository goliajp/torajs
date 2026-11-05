//! Conformance programs lowered and transformed for
//! `x86_64-unknown-linux-musl` as `tr build --target` does it: every
//! function the module holds must come out of the x86-64 emitters.

use torajs_codegen::isa::x86_64::Unsupported;
use torajs_codegen::isa::{Complete, Isa, X86_64};
use torajs_core::ssa::FuncId;
use torajs_link::target::Target;

use crate::cmd_build_lower::{Front, lower_to_ssa};

/// Each function of `case` (under `conformance/cases/`) the x86-64
/// emitters reject, with what they rejected.
fn rejected(case: &str) -> Vec<String> {
    let path = format!(
        "{}/../../conformance/cases/{case}",
        env!("CARGO_MANIFEST_DIR")
    );
    let target = Target::parse("x86_64-unknown-linux-musl").unwrap();
    let facts = crate::target_cpu::facts(X86_64::FACTS, target, None).unwrap();
    let conditions = crate::conditions_arg::with_defaults(&[]);
    let front = Front {
        conditions: &conditions,
        jsx: crate::jsx_base::jsx_base(crate::jsx_base::Command::Build { production: false }),
    };
    let module = lower_to_ssa(&path, &front, facts).expect("the case lowers");
    let module = torajs_egraph::transform_module(module);
    let mfacts = X86_64::module_facts(&module);
    (module.funcs.iter().enumerate())
        .filter(|(_, f)| !f.is_declaration())
        .filter_map(|(i, f)| {
            let e = X86_64::compile_module_function(f, FuncId(i as u32), &mfacts).err()?;
            Some(match e {
                Unsupported::Inst { block, index } => {
                    let b = f.blocks.iter().find(|b| b.id == block).unwrap();
                    format!("{}: {:?}", f.name, b.insts[index].kind)
                }
                other => format!("{}: {other:?}", f.name),
            })
        })
        .collect()
}

#[test]
fn hello_compiles_for_x86_64() {
    assert_eq!(rejected("m1-01-hello.ts"), Vec::<String>::new());
}

/// m2-04 sums in a loop the e-graph widens into vector lanes on a
/// target with vector nodes; x86-64 has none yet.
#[test]
fn small_cases_compile_for_x86_64() {
    for case in [
        "m1-02-arith.ts",
        "m1-05-for-loop.ts",
        "m1-09-string-concat.ts",
        "m1-11-recursion.ts",
        "m2-04-closure-as-arg.ts",
    ] {
        assert_eq!(rejected(case), Vec::<String>::new(), "{case}");
    }
}
