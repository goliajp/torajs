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
//! both sides of each one that differs there.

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

mod names;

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
        let relocs = cf.relocs.iter().map(|r| program_reloc(&m, r)).collect();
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
            true => r.is_named && names::unmangle(&r.class_name) == c.name,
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

/// Under `TORAJS_UNIT_DIFF_DUMP=<dir>`, write each side of a function
/// that differs into `<dir>/<name>.{prog,unit}`: its code as hex words
/// (what `llvm-mc --disassemble` reads), then its relocations as `#`
/// comments.
fn dump(name: &str, prog: (&[u8], &[Norm]), unit: (&[u8], &[Norm])) {
    let Some(dir) = std::env::var_os("TORAJS_UNIT_DIFF_DUMP") else {
        return;
    };
    for (side, (code, relocs)) in [("prog", prog), ("unit", unit)] {
        let mut text = String::new();
        for (i, w) in code.chunks(4).enumerate() {
            let hex: Vec<String> = w.iter().map(|b| format!("{b:#04x}")).collect();
            text.push_str(&format!("{} # {:#x}\n", hex.join(" "), i * 4));
        }
        let mut relocs = relocs.to_vec();
        relocs.sort();
        for (at, kind, target) in relocs {
            text.push_str(&format!("# reloc {at:#x} {kind} {target}\n"));
        }
        let path = std::path::Path::new(&dir).join(format!("{name}.{side}"));
        if let Err(e) = std::fs::write(&path, text) {
            eprintln!("error: cannot write `{}`: {e}", path.display());
        }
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
    (r.byte_offset, kind, names::unmangle(&target))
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
