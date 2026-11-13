//! `tr debug unit-diff <unit file> <program.ts>` — compile the program
//! whole against the unit's tags (`TORAJS_UNIT_TAGS`, under the
//! conservative mode and the `__vd_` calls) and compare each function
//! the two have in common: its machine code, and its relocations with
//! every target named the same way on both sides (a function by its
//! name, a string by its bytes, a data global by its name). Slot
//! trampolines, dispatchers and the unit's init are left out. Prints
//! how many were compared and how many agree, and each one that does
//! not with the first offset where it parts; exits non-zero when one
//! differs or none was compared.

use std::collections::HashMap;
use std::process::ExitCode;

use torajs_codegen::isa::{self, Arm64, Complete};
use torajs_codegen::reloc::{CallTarget, Reloc, RelocKind};
use torajs_core::ssa::{FuncId, Module};
use torajs_target::{Isa, Target};
use torajs_unit_build::front::Front;
use torajs_unit_build::torajs_unit::{
    ClassRow, DataRow, FieldRow, FunctionRow, RelocKind as UnitKind, RelocRow, RelocTargetRef,
    StringRow, UnitView,
};

/// One relocation, its target spelled the same way on both sides.
type Norm = (u32, &'static str, String);

pub(crate) fn run(args: &[String]) -> ExitCode {
    let [unit_path, input] = args else {
        eprintln!("USAGE: tr debug unit-diff <unit file> <program.ts>");
        return ExitCode::from(2);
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
    };
    let m = match crate::cmd_build_lower::lower_to_ssa(input, &front, facts, None) {
        Ok(m) => whole_program(m),
        Err(code) => return code,
    };
    let unit = UnitSide::of(view);
    let module_facts = I::module_facts(&m);
    let (mut compared, mut differ) = (0usize, Vec::new());
    for (i, f) in m.funcs.iter().enumerate() {
        let Some(&k) = unit.by_name.get(f.name.as_str()) else {
            continue;
        };
        if f.is_declaration() || skipped(&f.name, &unit.init) {
            continue;
        }
        let cf = match I::compile_module_function(f, FuncId(i as u32), &module_facts) {
            Ok((cf, _)) => cf,
            Err(e) => {
                eprintln!("not yet supported: {} {e:?}", f.name);
                return ExitCode::from(3);
            }
        };
        compared += 1;
        let row = view.row::<FunctionRow>(k);
        let ours: Vec<Norm> = cf.relocs.iter().map(|r| program_reloc(&m, r)).collect();
        let theirs: Vec<Norm> = (view.rows_in::<RelocRow>(row.relocs))
            .map(|r| unit.reloc(view, &r))
            .collect();
        if let Some(at) = first_difference((&cf.bytes, &ours), (row.code, &theirs)) {
            differ.push((f.name.to_string(), at));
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
    crate::cmd_build_prune::prune_unreachable(&mut m);
    let mut m = torajs_egraph::transform_module(m);
    crate::cmd_build_prune::prune_after_egraph(&mut m);
    m
}

/// Of the unit's class rows, named and anonymous, how many the program's
/// row of the same tag matches (a named row by its class, an anonymous
/// one by its field names in order), and how many there are; prints
/// each that does not match.
fn tag_rows(view: &UnitView, m: &Module) -> [(usize, usize); 2] {
    let mut out = [(0, 0); 2];
    for c in view.rows::<ClassRow>() {
        let row = m.class_layouts.get(c.tag as usize - 1);
        let same = row.is_some_and(|r| match c.is_named {
            true => r.is_named && r.class_name == c.name,
            false => {
                let ours = r.field_metadata.iter().map(|f| f.name.lossy());
                let theirs = view.rows_in::<FieldRow>(c.fields).map(|f| f.name);
                !r.is_named && r.field_metadata.len() == c.fields.len() && ours.eq(theirs)
            }
        });
        let k = usize::from(!c.is_named);
        if !same {
            let ours = row.map_or("(none)", |r| r.class_name.as_str());
            println!("  tag {} unit `{}` program `{ours}`", c.tag, c.name);
        }
        out[k].0 += usize::from(same);
        out[k].1 += 1;
    }
    out
}

fn skipped(name: &str, init: &str) -> bool {
    name.starts_with("__vdt_") || name.starts_with("__dispatch_") || name == init || name == "main"
}

/// The first byte offset where the two functions part: in the code, or
/// at a relocation that differs.
fn first_difference(a: (&[u8], &[Norm]), b: (&[u8], &[Norm])) -> Option<usize> {
    let code = (a.0.iter().zip(b.0).position(|(x, y)| x != y))
        .or_else(|| (a.0.len() != b.0.len()).then(|| a.0.len().min(b.0.len())));
    let mut ra = a.1.to_vec();
    let mut rb = b.1.to_vec();
    ra.sort();
    rb.sort();
    let reloc = (ra.iter().zip(&rb).find(|(x, y)| x != y))
        .map(|(x, y)| x.0.min(y.0) as usize)
        .or_else(|| {
            let longer = if ra.len() > rb.len() { &ra } else { &rb };
            longer.get(ra.len().min(rb.len())).map(|r| r.0 as usize)
        });
    match (code, reloc) {
        (Some(c), Some(r)) => Some(c.min(r)),
        (c, r) => c.or(r),
    }
}

fn program_reloc(m: &Module, r: &Reloc) -> Norm {
    let indexed = |s: &str, p: &str| s.strip_prefix(p).and_then(|n| n.parse::<usize>().ok());
    let name = |n: usize| m.func_name(FuncId(n as u32)).to_string();
    let lit = |n: usize, k: &str| {
        let s = &m.strings[n];
        string_text(k, &s.bytes, s.is_latin1)
    };
    let sym = |s: &str| {
        if let Some(n) = indexed(s, "__torajs_fn_") {
            name(n)
        } else if let Some(n) = indexed(s, "__torajs_boxed_") {
            match m.funcs[n].is_declaration() {
                true => name(n),
                false => format!("boxed {}", name(n)),
            }
        } else if let Some(n) = indexed(s, "__torajs_str_lit_") {
            lit(n, "str")
        } else if let Some(n) = indexed(s, "__torajs_str_dyn_") {
            lit(n, "dstr")
        } else {
            s.to_string()
        }
    };
    let (kind, target) = match &r.kind {
        RelocKind::CallSite { target } => match target {
            CallTarget::Func(f) => ("call", name(f.0 as usize)),
            CallTarget::Extern(n) => ("call", n.clone()),
        },
        RelocKind::Page21 { target_sym } => ("page21", sym(target_sym)),
        RelocKind::PageOff12 { target_sym } => ("pageoff12", sym(target_sym)),
        RelocKind::Pc32 { target_sym } => ("pc32", sym(target_sym)),
        RelocKind::AbsPtr64 { target_sym } => ("abs64", sym(target_sym)),
    };
    (r.byte_offset, kind, target)
}

fn string_text(kind: &str, bytes: &[u8], latin1: bool) -> String {
    let enc = if latin1 { "l" } else { "u" };
    format!("{kind} {enc}\"{}\"", bytes.escape_ascii())
}

/// The unit's functions by the names a program's functions go by.
struct UnitSide {
    by_name: HashMap<String, usize>,
    prefix: String,
    init: String,
}

impl UnitSide {
    fn of(view: &UnitView) -> Self {
        let prefix = format!("__tb_{}__", view.name().replace('/', "_"));
        let by_name = (view.rows::<FunctionRow>().enumerate())
            .map(|(k, f)| (Self::bare(&prefix, f.symbol).to_string(), k))
            .collect();
        let init = format!("{prefix}init");
        UnitSide {
            init: Self::bare(&prefix, &init).to_string(),
            by_name,
            prefix,
        }
    }

    fn bare<'a>(prefix: &str, s: &'a str) -> &'a str {
        s.strip_prefix(prefix).unwrap_or(s)
    }

    fn reloc(&self, view: &UnitView, r: &RelocRow) -> Norm {
        let func = |i: u32| {
            let f = view.row::<FunctionRow>(i as usize);
            Self::bare(&self.prefix, f.symbol).to_string()
        };
        let lit = |i: u32, k: &str| {
            let s = view.row::<StringRow>(i as usize);
            string_text(k, s.bytes, s.is_latin1)
        };
        let target = match r.target {
            RelocTargetRef::Func(i) => func(i),
            RelocTargetRef::BoxedEntry(i) => format!("boxed {}", func(i)),
            RelocTargetRef::StaticStr(i) => lit(i, "str"),
            RelocTargetRef::DynStr(i) => lit(i, "dstr"),
            RelocTargetRef::Data(i) => {
                let d = view.row::<DataRow>(i as usize);
                Self::bare(&self.prefix, d.name).to_string()
            }
            RelocTargetRef::Name(n) => Self::bare(&self.prefix, n).to_string(),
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
