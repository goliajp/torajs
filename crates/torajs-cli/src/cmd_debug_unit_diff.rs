//! `tr debug unit-diff <unit file> <program.ts>` — compile the program
//! whole against the unit's tags (`TORAJS_UNIT_TAGS`, under the
//! conservative mode, the `__vd_` calls and the unit modules' entries
//! opaque, `TORAJS_UNIT_OPAQUE`) and compare each function
//! the two have in common: its machine code, and its relocations with
//! every target named the same way on both sides (a function by its
//! name, a string by its bytes, a data global by its name; see `names`
//! for the names the program spells its own way). Slot
//! trampolines, dispatchers and the unit's init are left out. Prints
//! how many were compared and how many agree, and each one that does
//! not with the first offset where it parts; exits non-zero when one
//! differs or none was compared. `TORAJS_UNIT_DIFF_DUMP=<dir>` writes
//! both sides of each one that differs there. `--stub`: see `stub`.

use std::collections::HashMap;
use std::process::ExitCode;

use torajs_codegen::isa::{self, Arm64, Complete};
use torajs_codegen::reloc::{
    AsmCallTarget as CallTarget, AsmReloc as Reloc, AsmRelocKind as RelocKind, CodeRef,
};
use torajs_core::modules::symbol::ModuleKey;
use torajs_core::ssa::{FuncId, Module};
use torajs_target::{Isa, Target};
use torajs_unit_build::front::Front;
use torajs_unit_build::torajs_unit::{
    DataRow, FunctionRow, RelocKind as UnitKind, RelocRow, RelocTargetRef, StringRow, UnitView,
};

mod compare;
mod names;
mod stub;

use compare::{dump, first_difference, tag_rows};

/// One relocation, its target spelled the same way on both sides.
type Norm = (u32, &'static str, String);

pub(crate) fn run(args: &[String]) -> ExitCode {
    if args.first().is_some_and(|a| a.starts_with("--stub")) {
        return stub::run(args);
    }
    let [unit_path, input] = args else {
        return stub::usage();
    };
    let bytes = match std::fs::read(unit_path) {
        Ok(b) => b,
        Err(e) => {
            eprintln!("error: cannot read `{unit_path}`: {e}");
            return ExitCode::from(2);
        }
    };
    let view = match UnitView::parse(&bytes) {
        Ok(v) => v,
        Err(e) => {
            eprintln!("error: `{unit_path}` is not a unit: {e}");
            return ExitCode::from(2);
        }
    };
    // SAFETY: single-threaded subcommand entry point, before any compile.
    unsafe {
        std::env::set_var("TORAJS_UNIT_CONSERVATIVE", "1");
        std::env::set_var("TORAJS_VD_ALIAS", "1");
        std::env::set_var("TORAJS_UNIT_OPAQUE", "1");
        std::env::set_var("TORAJS_UNIT_TAGS", unit_path);
    }
    let Ok(target) = Target::host() else {
        eprintln!("error: this machine is not a target tr builds for");
        return ExitCode::from(2);
    };
    match target.isa() {
        Isa::Aarch64 => diff::<Arm64>(&view, input, target),
        Isa::X86_64 => diff::<isa::X86_64>(&view, input, target),
        Isa::Wasm32 => {
            eprintln!("error: tr has no code generator for `{target}` yet");
            ExitCode::from(2)
        }
    }
}

fn diff<I: Complete>(view: &UnitView, input: &str, target: Target) -> ExitCode {
    let facts = match crate::target_cpu::facts(I::FACTS, target, None) {
        Ok(f) => f,
        Err(e) => {
            eprintln!("error: {e}");
            return ExitCode::from(2);
        }
    };
    let front = Front {
        target: Some(target.spec()),
        conditions: target.profile().conditions(),
        jsx: Default::default(),
        test_patterns: &Default::default(),
        error_unit: None,
        paths_beside_executable: false,
    };
    let m = match crate::cmd_build_lower::lower_to_ssa(input, &front, facts, None) {
        Ok(m) => whole_program(m),
        Err(code) => return code,
    };
    let unit = UnitSide::of(view);
    let module_facts = I::module_facts(&m);
    // each program function the unit may hold, compiled: under its name
    // as the unit spells it, its code and its relocations
    let mut ours: Vec<(String, Vec<u8>, Vec<Norm>)> = Vec::new();
    for (i, f) in m.funcs.iter().enumerate() {
        let name = names::unmangle(&f.name);
        let candidate = unit.by_name.contains_key(&name) || name.contains("__closure_");
        if !candidate || f.is_declaration() || skipped(&name, &unit.init) {
            continue;
        }
        let cf = match I::compile_module_function(f, FuncId(i as u32), &module_facts) {
            Ok((cf, _)) => cf,
            Err(e) => {
                eprintln!("not yet supported: {} {e:?}", f.name);
                return ExitCode::from(3);
            }
        };
        let relocs = cf
            .relocs
            .iter()
            .map(|r| program_reloc(&m, r, false))
            .collect();
        ours.push((name, cf.bytes, relocs));
    }
    let theirs = |k: usize| -> Vec<Norm> {
        let row = view.row::<FunctionRow>(k);
        (view.rows_in::<RelocRow>(row.relocs))
            .map(|r| unit.reloc(view, &r))
            .collect()
    };
    // the pairs a closure's number does not hide, then those it did, to
    // a fixed point: a closure's own relocations name the next ones
    let mut closures = names::Closures::default();
    let pairs = |c: &names::Closures| -> Vec<(usize, usize)> {
        (ours.iter().enumerate())
            .filter_map(|(o, f)| Some((o, *unit.by_name.get(&c.unit_name(&f.0)?)?)))
            .collect()
    };
    loop {
        let mut learned = false;
        for (o, k) in pairs(&closures) {
            learned |= closures.learn(&ours[o].2, &theirs(k));
        }
        if !learned {
            break;
        }
    }
    let (mut compared, mut differ) = (0usize, Vec::new());
    for (o, k) in pairs(&closures) {
        compared += 1;
        let (name, bytes, relocs) = &ours[o];
        let relocs: Vec<Norm> = (relocs.iter())
            .map(|(at, kind, t)| (*at, *kind, closures.renumber(t)))
            .collect();
        let (code, theirs) = (view.row::<FunctionRow>(k).code, theirs(k));
        if let Some(at) = first_difference((bytes, &relocs), (code, &theirs)) {
            dump(name, (bytes, &relocs), (code, &theirs));
            differ.push((name.clone(), at));
        }
    }
    println!(
        "unit-diff {} vs {input}: compared {compared}, same {}, differ {}",
        view.name(),
        compared - differ.len(),
        differ.len()
    );
    let [named, anon] = tag_rows(view, &m);
    println!(
        "  tag rows the program fills as the unit does: named {}/{}, anonymous {}/{}",
        named.0, named.1, anon.0, anon.1
    );
    for (name, at) in &differ {
        println!("  {name} @{at:#x}");
    }
    std::mem::forget(m); // the process exits next
    if compared == 0 || !differ.is_empty() {
        ExitCode::from(1)
    } else {
        ExitCode::SUCCESS
    }
}

/// The module as `tr build` hands it to the code generator.
fn whole_program(mut m: Module) -> Module {
    torajs_unit_build::back::prune::prune_unreachable(&mut m);
    let mut m = torajs_egraph::transform_module(m);
    torajs_unit_build::back::prune::prune_after_egraph(&mut m);
    m
}

fn skipped(name: &str, init: &str) -> bool {
    name.starts_with("__vdt_") || name.starts_with("__dispatch_") || name == init || name == "main"
}

/// `r` with its target named; a declaration's boxed entry by its name, unless `boxed`
/// (both sides of `--stub` box the same functions, one defined and one declared).
fn program_reloc(m: &Module, r: &Reloc, boxed: bool) -> Norm {
    // a runtime declaration as a link (and a unit) names it; a unit's function as itself
    let link = Target::host().map_or("", torajs_unit_build::emit_names::symbol_prefix);
    let name = |n: usize| {
        let id = FuncId(n as u32);
        let runtime = m.funcs[n].is_declaration() && !m.unit_code.contains(&id);
        [if runtime { link } else { "" }, m.func_name(id)].concat()
    };
    let lit = |n: usize, k: &str| {
        let s = &m.strings[n];
        string_text(k, &s.bytes, s.is_latin1)
    };
    let sym = |target: &CodeRef| {
        use torajs_core::ssa::GlobalTarget;
        match target {
            CodeRef::FnAddr(id) | CodeRef::Global(GlobalTarget::FnAddr(id)) => name(id.0 as usize),
            CodeRef::BoxedEntry(id) | CodeRef::Global(GlobalTarget::BoxedEntry(id)) => {
                let n = id.0 as usize;
                if m.funcs[n].is_declaration() && !boxed {
                    name(n)
                } else {
                    format!("boxed {}", name(n))
                }
            }
            CodeRef::StaticStr(id) => lit(id.0 as usize, "str"),
            CodeRef::Str(id) => lit(id.0 as usize, "dstr"),
            _ => target.legacy_name().into_owned(),
        }
    };
    let (kind, target) = match &r.kind {
        RelocKind::CallSite { target } => match target {
            CallTarget::Func(f) => ("call", name(f.0 as usize)),
            CallTarget::Extern(n) => ("call", n.legacy_name().into_owned()),
        },
        RelocKind::Page21 { target_sym } => ("page21", sym(target_sym)),
        RelocKind::PageOff12 { target_sym } => ("pageoff12", sym(target_sym)),
        RelocKind::Pc32 { target_sym } => ("pc32", sym(target_sym)),
        RelocKind::AbsPtr64 { target_sym } => ("abs64", sym(target_sym)),
    };
    (r.byte_offset, kind, names::unmangle(&target))
}

fn string_text(kind: &str, bytes: &[u8], latin1: bool) -> String {
    let enc = if latin1 { "l" } else { "u" };
    format!("{kind} {enc}\"{}\"", bytes.escape_ascii())
}

/// The unit's functions by the names a program's functions go by.
struct UnitSide {
    by_name: HashMap<String, usize>,
    key: ModuleKey,
    init: String,
}

impl UnitSide {
    fn of(view: &UnitView) -> Self {
        let key = ModuleKey::of(view.name());
        let by_name = (view.rows::<FunctionRow>().enumerate())
            .map(|(k, f)| (Self::bare(&key, f.symbol).to_string(), k))
            .collect();
        UnitSide {
            init: key.member("init"),
            by_name,
            key,
        }
    }

    /// `s` without the unit's local head; a member keeps its name.
    fn bare<'a>(key: &ModuleKey, s: &'a str) -> &'a str {
        key.local_of(s).unwrap_or(s)
    }

    fn reloc(&self, view: &UnitView, r: &RelocRow) -> Norm {
        let func = |i: u32| {
            let f = view.row::<FunctionRow>(i as usize);
            Self::bare(&self.key, f.symbol).to_string()
        };
        let lit = |i: u32, k: &str| {
            let s = view.row::<StringRow>(i as usize);
            string_text(k, s.bytes, s.is_latin1)
        };
        let prefix = match view.format() {
            torajs_unit_build::torajs_unit::Format::MachO => "_",
            _ => "",
        };
        let target = match r.target {
            RelocTargetRef::Func(i) => func(i),
            RelocTargetRef::BoxedEntry(i) => format!("boxed {}", func(i)),
            RelocTargetRef::StaticStr(i) => lit(i, "str"),
            RelocTargetRef::DynStr(i) => lit(i, "dstr"),
            RelocTargetRef::Data(i) => {
                let d = view.row::<DataRow>(i as usize);
                Self::bare(&self.key, d.name).to_string()
            }
            RelocTargetRef::Runtime(name) => [prefix, name].concat(),
            RelocTargetRef::Program(name) => {
                let symbol = torajs_unit_build::emit_names::program_symbol(prefix, name);
                Self::bare(&self.key, &symbol).to_string()
            }
        };
        let kind = match r.kind {
            UnitKind::CallSite => "call",
            UnitKind::Page21 => "page21",
            UnitKind::PageOff12 => "pageoff12",
            UnitKind::Pc32 => "pc32",
            UnitKind::AbsPtr64 => "abs64",
        };
        (r.offset, kind, target)
    }
}
