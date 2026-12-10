//! The guarded stubs a program linked against the runtime archive
//! carries: each shadows a runtime member while its guard says the
//! program cannot reach it (`torajs_link::link_config::GuardedStub`).
//! The prelinked image has none to shadow, so only the archive link
//! asks.

use torajs_core::ssa::{InstKind, Module, Operand};
use torajs_link::format::ObjectFormat;
use torajs_link::link_config::{Guard, GuardedStub, StubCode};
use torajs_unit_build::back::glue::Glue;
use torajs_unit_build::back::reject_stub::reject_stub_body;
use torajs_unit_build::back::units::PlacedFacts;

use crate::cmd_build_dispatch_judge::DispatchJudgment;
use crate::cmd_build_dispatch_stubs::stub_off;

mod buffer_stubs;
pub(crate) use buffer_stubs::buffer_stubs;

/// The policy stubs, the dispatch judgment's `judged` ones, the
/// url-inspect install stubs and the function-kind stubs, in link
/// order.
pub(crate) fn collect<F: ObjectFormat, I: Glue>(
    judged: Vec<GuardedStub>,
    ssa_module: &Module,
    unit: &[PlacedFacts],
) -> Vec<GuardedStub> {
    let mut stubs = crate::cmd_build_elide::guarded_stubs::<F, I>();
    stubs.extend(judged);
    stubs.extend(crate::cmd_build_elide::url_inspect_install_stubs::<F, I>(
        ssa_module,
    ));
    if !stub_off() {
        stubs.extend(fn_kind_stubs::<F, I>(ssa_module, unit));
    }
    stubs
}

/// The dispatch judgment's guarded stubs: the RegExp world's seams
/// and, when the judgment offers them, the buffer kernels'.
pub(crate) fn judged<F: ObjectFormat, I: Glue>(j: &DispatchJudgment) -> Vec<GuardedStub> {
    let mut stubs = crate::cmd_build_dispatch_stubs::regexp_world_stubs::<F, I>(
        j.stub_regexp_protocol,
        j.regexp_protocol_answers_zero,
        j.stub_regexp_algorithms,
        j.stub_ctor_regexp,
    );
    if j.offer_buffer_stubs {
        stubs.extend(buffer_stubs::<F, I>(j.stub_printers));
    }
    stubs
}

/// The function-kind seams (torajs-dispatch): `__torajs_genfn_proto` /
/// `__torajs_genfn_ctor` answer a generator or async generator
/// function's [[Prototype]] / `constructor`, `__torajs_asyncfn_proto` /
/// `__torajs_asyncfn_ctor` an async function's.
use torajs_link::symbol::{StandIn, stand_in};

const FN_KIND_SEAMS: [StandIn; 4] = [
    StandIn::__torajs_genfn_proto,
    StandIn::__torajs_genfn_ctor,
    StandIn::__torajs_asyncfn_proto,
    StandIn::__torajs_asyncfn_ctor,
];

/// The runtime enters the generator pair of [`FN_KIND_SEAMS`] only for
/// a closure cell whose header carries `FLAG_FN_GENERATOR`, the async
/// pair only for one carrying `FLAG_FN_ASYNC` without it, and the one
/// writer of either bit is the header store a function of that kind
/// makes when its closure is minted. A pair whose kind no function of
/// the program mints, and that no user function calls itself (a
/// declaration's `getPrototypeOf` / `constructor` read does), gets
/// stubs (fam 66 / 67), guarded like the RegExp-world ones: applied
/// only while some live atom imports the seam. The kind's intrinsics
/// then leave the product with the seam's default body.
/// A placed unit's functions (`unit`) count as the program's.
fn fn_kind_stubs<F: ObjectFormat, I: Glue>(
    module: &Module,
    unit: &[PlacedFacts],
) -> Vec<GuardedStub> {
    let closure = torajs_rc::Tag::Closure as i32;
    let gen_bit = i32::from(torajs_rc::flags::FLAG_FN_GENERATOR) << 16;
    let async_bit = i32::from(torajs_rc::flags::FLAG_FN_ASYNC) << 16;
    // which seam the call of `f` enters, if any: the first function of
    // a seam's name is its declaration, looked up only for a callee of
    // that name, so a program calling no seam walks no declaration list
    let seam_of = |f: usize| {
        let name = module.funcs[f].name.as_str();
        let k = FN_KIND_SEAMS.iter().position(|s| s.c_name() == name)?;
        (module.funcs.iter().position(|g| g.name == name) == Some(f)).then_some(k)
    };
    // per pair (generator, async): some function mints the kind or
    // calls one of its two seams
    let mut kept = [false; 2];
    let store = |kept: &mut [bool; 2], v: i32| {
        if v & 0xffff == closure {
            kept[0] |= v & gen_bit != 0;
            kept[1] |= v & (gen_bit | async_bit) == async_bit;
        }
    };
    for v in unit.iter().flat_map(|p| &p.facts.header_stores) {
        store(&mut kept, *v);
    }
    for i in module
        .funcs
        .iter()
        .flat_map(|f| &f.blocks)
        .flat_map(|b| &b.insts)
    {
        match &i.kind {
            InstKind::Store(Operand::ConstI32(v), _, 4) => store(&mut kept, *v),
            InstKind::Call(f, _) => {
                if let Some(k) = seam_of(f.0 as usize) {
                    kept[k / 2] = true;
                }
            }
            _ => {}
        }
    }
    let unit_calls = unit.iter().flat_map(|p| &p.facts.calls);
    for k in unit_calls.filter_map(|c| FN_KIND_SEAMS.iter().position(|s| s.c_name() == c.callee)) {
        kept[k / 2] = true;
    }
    let mut stubs = Vec::new();
    for (k, sym) in FN_KIND_SEAMS.into_iter().enumerate() {
        if kept[k / 2] {
            continue;
        }
        let (bytes, relocs) = reject_stub_body::<F, I>(66 + k as u32 / 2);
        let code = StubCode {
            bytes,
            relocs,
            frame: I::REJECT_FRAME,
        };
        let sym = stand_in::<F>(sym);
        stubs.push(GuardedStub::new(sym, code, Guard::Symbols(Vec::new())));
    }
    stubs
}

#[cfg(test)]
mod tests {
    use super::*;
    use torajs_codegen::isa::{Arm64, Isa};
    use torajs_core::{check, lexer, parser, ssa_lower};
    use torajs_link::format::MachO;

    fn lower(src: &str) -> Module {
        let tokens = lexer::tokenize(src).expect("fixture lexes");
        let mut ast = parser::parse(src, &tokens).expect("fixture parses");
        ast.source = src.to_string();
        ast.warm_newline_cache();
        torajs_unit_build::run_ast_prelude(&mut ast).expect("prelude");
        torajs_unit_build::run_ast_desugar_pipeline(&mut ast).expect("desugar");
        let artifacts = check::check_with_arity(&ast).expect("fixture checks");
        ssa_lower::lower_with_arity(&ast, &artifacts, Arm64::FACTS)
    }

    /// The stubbed seams of `src`, unprefixed, in seam order.
    fn stubbed(src: &str) -> Vec<String> {
        stubbed_with(src, &[])
    }

    /// The same, the program linking a unit whose placed code is `unit`.
    fn stubbed_with(src: &str, unit: &[PlacedFacts]) -> Vec<String> {
        fn_kind_stubs::<MachO, Arm64>(&lower(src), unit)
            .into_iter()
            .map(|s| s.sym.spelled().trim_start_matches('_').to_string())
            .collect()
    }

    fn seams(pair: &[usize]) -> Vec<String> {
        pair.iter()
            .map(|&i| {
                FN_KIND_SEAMS[i]
                    .c_name()
                    .trim_start_matches('_')
                    .to_string()
            })
            .collect()
    }

    /// No function of either kind and no direct seam call: all four.
    #[test]
    fn a_program_without_either_kind_stubs_both_pairs() {
        assert_eq!(stubbed("console.log(1)\n"), seams(&[0, 1, 2, 3]));
    }

    /// A generator's closure mint keeps the generator pair, and an
    /// async generator's (both bits) keeps the same pair.
    #[test]
    fn a_generator_mint_keeps_the_generator_pair() {
        let gen_src = "function* g() { yield 1 }\nconst v: any = g\nconsole.log(typeof v)\n";
        assert_eq!(stubbed(gen_src), seams(&[2, 3]));
        let agen_src = "async function* g() { yield 1 }\nconst v: any = g\nconsole.log(typeof v)\n";
        assert_eq!(stubbed(agen_src), seams(&[2, 3]));
    }

    /// An async function's closure mint keeps the async pair.
    #[test]
    fn an_async_mint_keeps_the_async_pair() {
        let src = "async function f() {}\nconst v: any = f\nconsole.log(typeof v)\n";
        assert_eq!(stubbed(src), seams(&[0, 1]));
    }

    /// A placed unit function's header store and seam call count as
    /// the program's own.
    #[test]
    fn a_unit_s_mint_or_seam_call_keeps_its_pair() {
        use torajs_unit_build::link_facts::{Call, FnFacts};
        let closure = torajs_rc::Tag::Closure as i32;
        let gen_bit = i32::from(torajs_rc::flags::FLAG_FN_GENERATOR) << 16;
        let placed = |facts| PlacedFacts {
            slot: 0,
            symbol: "__tm.error.76d2739757769147.f".into(),
            facts,
        };
        let mint = placed(FnFacts {
            header_stores: vec![closure | gen_bit],
            ..FnFacts::default()
        });
        assert_eq!(stubbed_with("console.log(1)\n", &[mint]), seams(&[2, 3]));
        let call = placed(FnFacts {
            calls: vec![Call {
                callee: FN_KIND_SEAMS[2].c_name().to_string(),
                has_body: false,
                args: Vec::new(),
            }],
            ..FnFacts::default()
        });
        assert_eq!(stubbed_with("console.log(1)\n", &[call]), seams(&[0, 1]));
    }

    /// A declaration's static `getPrototypeOf` calls the generator
    /// seam itself, which keeps the pair with no closure minted.
    #[test]
    fn a_direct_seam_call_keeps_its_pair() {
        let src = "function* g() { yield 1 }\nconsole.log(Object.getPrototypeOf(g) !== null)\n";
        assert_eq!(stubbed(src), seams(&[2, 3]));
    }
}
