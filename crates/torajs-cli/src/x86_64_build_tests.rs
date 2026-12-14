//! Conformance programs lowered and transformed for
//! `x86_64-unknown-linux-musl` as `tr build --target` does it: every
//! function the module holds must come out of the x86-64 emitters.

use torajs_codegen::isa::x86_64::Unsupported;
use torajs_codegen::isa::{Complete, Isa, X86_64};
use torajs_core::ssa::FuncId;
use torajs_target::Target;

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
    let conditions = crate::conditions_arg::with_defaults(target.profile(), &[]);
    let front = Front {
        target: Some(target.spec()),
        conditions: &conditions,
        jsx: crate::jsx_base::jsx_base(crate::jsx_base::Command::Build { production: false }),
        test_patterns: &Default::default(),
        error_unit: None,
        paths_beside_executable: false,
        compiles_strings: false,
    };
    let module = lower_to_ssa(&path, &front, facts, None).expect("the case lowers");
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

/// Cases whose functions retain, release or box an any value, each of
/// which also runs to the expected output under qemu-x86_64.
const REFCOUNTED: &[&str] = &[
    "m2a-001-prim-prototype.ts",
    "m2d-001-class-instance-prototype.ts",
    "m2e-001-constructor-eq.ts",
    "m2f-001-prototype-call.ts",
    "m2g-001-runtime-key-hasown.ts",
    "m2i-001-instanceof-builtin.ts",
    "m4-01-throw-catch.ts",
    "m4-02-throw-prop-2-deep.ts",
    "m4-03-finally.ts",
    "m4-04-return-runs-finally.ts",
    "m4-05-throw-string.ts",
    "m5-01-class-basic.ts",
    "m5-02-class-mutator.ts",
    "m5-03-class-multifield.ts",
    "m5-04-class-multiple-instances.ts",
    "m5-05-class-method-chain.ts",
    "m5-06-class-extends-basic.ts",
    "m5-07-class-extends-multilevel.ts",
    "m5-08-class-extends-inherited-method.ts",
    "m5-09-class-self-ref.ts",
    "m5-10-class-arr-of-self.ts",
    "m6-08-string-array.ts",
    "machine-no-forof-001.ts",
    "main-block-guard-memo-001.ts",
    "main-drain-elide-001.ts",
    "main-drain-elide-002.ts",
    "map-001-basic.ts",
    "map-003-foreach.ts",
    "map-006-class-method-name-collision.ts",
    "map-007-chain-method-name-collision.ts",
    "map-for-of-001.ts",
    "map-get-any-value-001.ts",
    "map-getorinsert-001.ts",
    "map-getorinsertcomputed-cb-this-001.ts",
    "map-group-by-array-001.ts",
    "map-groupby-runtime-key-001.ts",
    "map-hole-stub-002.ts",
    "map-hole-stub-003.ts",
    "map-hole-stub-004.ts",
    "map-hole-stub-005.ts",
    "map-hole-stub-006.ts",
    "map-hole-stub-007.ts",
    "map-hole-stub-008.ts",
    "map-hole-stub-009.ts",
    "map-hole-stub-010.ts",
    "map-hole-stub-011.ts",
    "map-init-mixed-pair-arr-001.ts",
    "map-key-fn-foreach-001.ts",
    "map-key-shapes-001.ts",
    "map-key-substr-view-001.ts",
    "map-num-lane-any-write-001.ts",
    "map-num-lane-get-001.ts",
    "map-num-lane-values-001.ts",
    "map-set-global-recv-001.ts",
    "map-set-iterable-init-001.ts",
    "map-set-literal-element-release-001.ts",
    "map-set-missing-args-001.ts",
    "map-str-find-share-001.ts",
    "map-str-hint-generation-001.ts",
    "map-str-hint-generation-002.ts",
    "map-typed-payload-admit-001.ts",
    "map-upsert-computed-001.ts",
    "mapset-foreach-param-seed-001.ts",
    "mapset-foreach-thisarg-001.ts",
    "mapset-foreach-typed-cb-001.ts",
    "mapset-inline-new-chain-001.ts",
    "math-call-throw-check-001.ts",
    "math-call-throw-check-002.ts",
    "math-hypot-value-001.ts",
    "math-imul-inline-001.ts",
    "math-int32-tonumber-arg-001.ts",
    "math-minmax-tonumber-arg-001.ts",
    "math-unary-tonumber-arg-001.ts",
    "mcall-class-primitive-this-001.ts",
    "mcall-class-priv-brand-001.ts",
    "mcall-class-priv-brand-002.ts",
    "mcall-class-rebind-001.ts",
    "member-assign-expr-value-001.ts",
    "member-assign-expr-value-rc-001.ts",
    "member-assign-named-fn-001.ts",
    "member-assign-objlit-layout-001.ts",
    "member-assign-share-001.ts",
    "member-keyword-var-001.ts",
    "member-narrow-chain-001.ts",
    "member-narrow-index-001.ts",
    "member-owned-receiver-001.ts",
    "member-read-undefined-shadow-001.ts",
    "method-any-return-001.ts",
    "method-any-return-iface-001.ts",
    "method-any-return-iface-002.ts",
    "method-any-return-iface-003.ts",
    "method-any-return-iface-literal-001.ts",
    "method-any-return-iface-literal-002.ts",
    "method-any-return-iface-literal-003.ts",
    "method-any-return-iface-literal-004.ts",
    "method-any-return-iface-literal-005.ts",
    "method-any-return-iface-literal-006.ts",
    "method-any-return-iface-literal-007.ts",
    "method-any-return-iface-literal-008.ts",
    "method-any-return-iface-literal-009.ts",
    "method-any-return-iface-literal-010.ts",
    "method-any-return-iface-literal-011.ts",
    "method-any-return-iface-literal-012.ts",
    "method-any-return-iface-literal-013.ts",
    "method-any-return-iface-literal-014.ts",
    "method-any-return-iface-literal-016.ts",
    "method-any-return-iface-literal-017.ts",
    "method-any-return-iface-literal-018.ts",
    "method-any-return-iface-literal-020.ts",
    "method-any-return-iface-literal-021.ts",
    "method-any-return-iface-literal-022.ts",
    "method-any-return-iface-literal-023.ts",
    "method-any-return-iface-literal-024.ts",
    "method-any-return-iface-literal-025.ts",
    "method-any-return-iface-literal-027.ts",
    "method-any-return-iface-literal-028.ts",
    "method-any-return-iface-literal-029.ts",
    "method-any-return-iface-literal-030.ts",
    "method-any-return-iface-literal-031.ts",
    "method-any-return-iface-literal-032.ts",
    "method-any-return-inherit-001.ts",
    "method-arg-arrow-context-001.ts",
    "method-arg-optional-fill-001.ts",
    "method-cb-annotated-value-001.ts",
    "method-cb-annotated-value-002.ts",
    "method-cb-annotated-value-003.ts",
    "method-cb-override-001.ts",
    "method-cb-written-001.ts",
    "method-cb-written-002.ts",
    "method-dflt-after-hole-001.ts",
    "method-name-shared-width-001.ts",
    "method-rebind-guard-001.ts",
    "method-sibling-fraction-001.ts",
    "method-value-any-call-receiver-001.ts",
    "method-value-default-001.ts",
    "method-value-default-async-001.ts",
    "method-value-default-expr-001.ts",
    "method-value-default-null-001.ts",
    "method-value-default-passed-001.ts",
    "method-value-default-this-001.ts",
    "method-value-default-virtual-001.ts",
    "method-value-entry-extra-args-001.ts",
    "method-value-fn-slots-001.ts",
    "micro-001-queueMicrotask-basic.ts",
    "micro-002-queueMicrotask-named-fn.ts",
    "micro-003-queueMicrotask-nested.ts",
    "misc-shortstr-groupby-regex-promise-001.ts",
    "mixed-arr-hof-param-001.ts",
    "mod-bare-named-export-001.ts",
    "mod-dynamic-import-001.ts",
    "mod-dynamic-import-async-001.ts",
    "mod-dynamic-import-options-001.ts",
    "mod-dynamic-import-then-001.ts",
    "mod-namespace-import-001.ts",
    "mono-clone-composites-001.ts",
    "mono-closure-clone-001.ts",
    "mono-closure-clone-002.ts",
    "mono-spec-inferred-anchor-miss-001.ts",
    "mono-spec-member-miss-undefined-eq-001.ts",
    "mutable-let-widen-001.ts",
];

#[test]
fn refcounting_and_boxing_cases_compile_for_x86_64() {
    for case in REFCOUNTED {
        assert_eq!(rejected(case), Vec::<String>::new(), "{case}");
    }
}
