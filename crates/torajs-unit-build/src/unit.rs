//! A built-in module compiled on its own, as a unit: its source is a
//! program that only imports it, the front half lowers that program
//! with the unit's marks on, and every function with a body is compiled
//! where it stands. Nothing is pruned for being unreachable (the unit
//! has no `main`; its entries are `Module::unit_entries`), and nothing
//! the link of a program adds is added.

use std::process::ExitCode;

use torajs_codegen::CompiledFunction;
use torajs_codegen::isa::Complete;
use torajs_core::ast::unit_marks::{UnitSource, UnitSpec};
use torajs_core::ssa::{FuncId, Module, TargetFacts};
use torajs_link::phase_timer::PhaseTimer;
use torajs_target::Target;

use crate::front::Front;
use crate::lint::{self, Violation};
use crate::refs::{Census, census};
use crate::surface::Surface;

/// What a unit is compiled for.
pub struct UnitTarget<'a> {
    pub target: Target,
    pub facts: TargetFacts,
    /// The runtime image a program built for `target` links against.
    pub image: &'a [u8],
}

impl UnitTarget<'_> {
    /// Whether every core a build for `target` runs on has FEAT_JSCVT
    /// when the build names no core: every Apple arm64 core has, while
    /// a Linux arm64 build assumes the Armv8.0 baseline. A unit is
    /// compiled for those cores.
    pub fn every_core_has_jscvt(target: Target) -> bool {
        target.isa() == torajs_target::Isa::Aarch64 && target.os() == torajs_target::Os::Darwin
    }
}

/// A compiled unit.
pub struct Unit {
    pub spec: UnitSpec,
    pub target: Target,
    /// The module's source as written.
    pub surface: Surface,
    /// The module as the code generator read it.
    pub module: Module,
    /// Each function with a body, compiled.
    pub funcs: Vec<(FuncId, CompiledFunction)>,
    /// The code offset ranges of each function's loops, as `funcs`.
    pub loops: Vec<Vec<(u32, u32)>>,
    /// What each relocation of `funcs` names.
    pub refs: Census,
}

impl Unit {
    /// What the unit's header records of its sources: the hash of the
    /// module's source as written, or for the injected hierarchy, which
    /// no source writes, of the compiler sources that define it.
    pub fn source_hash(&self) -> [u8; 32] {
        match self.spec.source {
            UnitSource::Module => torajs_crypto::sha2::sha256(self.surface.ast.source.as_bytes()),
            UnitSource::ErrorHierarchy => torajs_core::ast::unit_marks::stub::ERROR_UNIT_SOURCES,
        }
    }
}

/// Compile the built-in module `name`, or the injected `Error`
/// hierarchy when `name` is [`torajs_core::ast::unit_marks::ERROR_UNIT`],
/// as a unit whose class tags start after `tag_base`. A failure has printed its diagnostic; a breach of
/// the unit lint outside its known list is one.
pub fn compile_unit<I: Complete>(
    name: &str,
    tag_base: u32,
    at: UnitTarget<'_>,
) -> Result<Unit, ExitCode> {
    let spec = UnitSpec::named(name, tag_base);
    let front = Front {
        target: Some(at.target.spec()),
        conditions: at.target.profile().conditions(),
        jsx: Default::default(),
        test_patterns: &Default::default(),
        error_unit: None,
    };
    // the injected hierarchy has no source: the program is empty, and
    // the class injection lands every class of it under the unit's spec
    let (surface, src) = match spec.source {
        UnitSource::Module => (
            Surface::of_builtin(name),
            format!("import \"node:{name}\";"),
        ),
        UnitSource::ErrorHierarchy => (Ok(Surface::of_error_hierarchy(&spec)), String::new()),
    };
    let surface = surface.map_err(|e| {
        eprintln!("error: {e}");
        ExitCode::from(1)
    })?;
    refuse(name, lint::source(&surface))?;
    let input = format!("unit:{name}");
    let t = PhaseTimer::start(1);
    let mut module = crate::front::lower(&input, &src, (&front, Some(&spec)), at.facts, (None, t))?;
    refuse(name, lint::module(&surface, &module))?;
    compact(&mut module);
    let module = torajs_egraph::transform_module(module);
    let facts = I::module_facts(&module);
    let (mut funcs, mut loops) = (Vec::new(), Vec::new());
    for (i, f) in module.funcs.iter().enumerate() {
        if f.is_declaration() {
            continue;
        }
        let id = FuncId(i as u32);
        match I::compile_module_function(f, id, &facts) {
            Ok((cf, l)) => {
                funcs.push((id, cf));
                loops.push(l);
            }
            Err(e) => {
                eprintln!("not yet supported: {} {e:?}", f.name);
                return Err(ExitCode::from(3));
            }
        }
    }
    let refs = census(&module, &funcs, at.image);
    Ok(Unit {
        spec,
        target: at.target,
        surface,
        module,
        funcs,
        loops,
        refs,
    })
}

/// Print every breach of the unit lint in `module`; `Err` when one is
/// off the known list.
fn refuse(module: &str, breaches: Vec<Violation>) -> Result<(), ExitCode> {
    let mut stop = false;
    for v in &breaches {
        let known = lint::is_known(module, v);
        stop |= !known;
        let head = if known {
            "note: known unit lint breach"
        } else {
            "error[unit-lint]"
        };
        let place = v.at.map_or(String::new(), |p| {
            format!(" (piece {} line {})", p.piece, p.line)
        });
        eprintln!("{head}: node:{module} {:?} `{}`{place}", v.rule, v.name);
    }
    if stop { Err(ExitCode::from(1)) } else { Ok(()) }
}

/// Drop the declarations nothing names, keeping those the e-graph and
/// the code generator look up by name, as `tr build` does before the
/// e-graph.
fn compact(module: &mut Module) {
    let keep: Vec<&str> = (torajs_egraph::func_ids::LOOKED_UP_BY_NAME.iter())
        .chain(&torajs_codegen::LOOKED_UP_BY_NAME)
        .copied()
        .collect();
    torajs_core::ssa::compact::compact_declarations(module, &keep, drop);
}
