//! Signature rows of accessors, generic methods, any twins and the
//! instances of generic entries: what
//! they state, that they read back as written, and that the link's
//! check refuses a row altered after the fact.

use torajs_core::ssa::{FuncId, Function, Module, Type};
use torajs_unit as fmt;
use torajs_unit::UnitView;

use super::super::check;
use super::sample;
use crate::surface::Surface;

/// A class with an accessor pair, a plain method spelled like a getter
/// of another accessor, a generic method, a rest method, a getter of
/// the class's type parameter and a static method.
const FACES: &str = "export class Box<T> {
  v: number = 0;
  get size(): number { return this.v; }
  set size(n: number) { this.v = n; }
  get raw(): boolean { return true; }
  raw_get(): string { return \"\"; }
  pick<U>(u: U, t: T): U { return u; }
  all(...xs: number[]): number { return xs.length; }
  get first(): T { return this.v as any; }
  static make(n: number): number { return n; }
}
";

/// An entry: its name, SSA parameters and result, and the source
/// parameter and result annotations its row states.
type Entry = (
    &'static str,
    Vec<Type>,
    Type,
    Vec<&'static str>,
    &'static str,
);

/// Each entry of [`FACES`] a program calls by name, any twins beside
/// the typed methods.
fn entries() -> Vec<Entry> {
    use Type::{Any, F64, Ptr, Void};
    vec![
        ("__cm_Box__size_get", vec![Ptr], F64, vec![], "number"),
        (
            "__cm_Box__size_set",
            vec![Ptr, F64],
            Void,
            vec!["number"],
            "void",
        ),
        ("__cmany_Box__size_get", vec![Any], Any, vec![], "any"),
        (
            "__cmany_Box__size_set",
            vec![Any, Any],
            Any,
            vec!["any"],
            "any",
        ),
        ("__cm_Box__raw_get", vec![Ptr], Ptr, vec![], "string"),
        (
            "__cm_Box__pick",
            vec![Ptr, Any, Any],
            Any,
            vec!["U", "T"],
            "U",
        ),
        (
            "__cmany_Box__pick",
            vec![Any, Any, Any],
            Any,
            vec!["any", "any"],
            "any",
        ),
        (
            "__boxed___cmany_Box__all",
            vec![Any, Any],
            Any,
            vec!["any[]"],
            "any",
        ),
    ]
}

/// The index of `__cmany_Box__pick` in [`entries`].
const TWIN: usize = 6;

fn surface() -> Surface {
    Surface::parse(&[FACES]).expect("the class parses")
}

/// The module holding [`entries`], and a unit carrying their rows.
fn face_unit() -> (Module, fmt::Unit) {
    let mut module = Module::default();
    for (name, params, ret, _, _) in entries() {
        let mut f = Function::new(name, ret);
        for (i, p) in params.into_iter().enumerate() {
            f.add_param(p, &format!("p{i}"));
        }
        module.funcs.push(f);
    }
    let mut types: Vec<String> = Vec::new();
    let mut ty = |t: &str| match types.iter().position(|x| x == t) {
        Some(i) => i as u32,
        None => {
            types.push(t.to_string());
            types.len() as u32 - 1
        }
    };
    let ids = (0..module.funcs.len()).map(|k| (k as u32, FuncId(k as u32)));
    let rows = crate::emit_sigs::rows_of(&module, &surface(), "init", ids, &mut ty)
        .expect("the source states every face");
    let mut u = sample();
    let blank = u.functions[3].clone();
    u.functions = (entries().iter())
        .map(|(name, ..)| fmt::Function {
            symbol: (*name).into(),
            ..blank.clone()
        })
        .collect();
    u.types = types;
    u.signatures = rows;
    (module, u)
}

/// The rows read back from a written unit are the rows written, and
/// state the source's faces: an accessor's from its getter or setter,
/// a plain method's before an accessor's of the same spelling, a twin
/// its own all-`any` face.
#[test]
fn signature_rows_of_accessors_and_twins_read_back() {
    let (_, u) = face_unit();
    let bytes = u.write();
    let back = UnitView::parse(&bytes).expect("the unit parses").to_unit();
    assert_eq!(back.signatures, u.signatures);
    assert_eq!(back.types, u.types);
    assert_eq!(back.signatures.len(), entries().len());
    let text = |t: u32| back.types[t as usize].as_str();
    for (s, (name, _, _, params, ret)) in back.signatures.iter().zip(entries()) {
        let said: Vec<&str> = s.params.iter().map(|&t| text(t)).collect();
        assert_eq!((said, text(s.ret)), (params, ret), "{name}");
    }
}

/// A twin of no method of the class has no face.
#[test]
fn an_entry_without_a_source_face_is_named() {
    let mut module = Module::default();
    module
        .funcs
        .push(Function::new("__cmany_Box__gone", Type::Any));
    let ids = std::iter::once((0, FuncId(0)));
    let err = crate::emit_sigs::rows_of(&module, &surface(), "init", ids, &mut |_| 0)
        .expect_err("no member `gone`");
    assert!(err.contains("__cmany_Box__gone"), "{err}");
}

/// The link's check takes the rows as written and refuses the unit
/// once a twin's row states another result or parameter.
#[test]
fn a_twin_s_altered_signature_row_fails_the_link_check() {
    let (module, u) = face_unit();
    let slots: Vec<Option<usize>> = (0..module.funcs.len()).map(Some).collect();
    let checked = |u: &fmt::Unit| {
        let bytes = u.write();
        let view = UnitView::parse(&bytes).expect("the unit parses");
        check::signatures(&view, &module, &slots)
    };
    assert_eq!(checked(&u), Ok(()));
    let (_, f64_text) = crate::emit_sigs::ssa_face(&module, FuncId(0));
    let f64_at = u.types.iter().position(|t| *t == f64_text);
    let f64_at = f64_at.expect("the getter returns f64") as u32;
    let mut ret = u.clone();
    ret.signatures[TWIN].ssa_ret = f64_at;
    let err = checked(&ret).expect_err("the twin returns any, not f64");
    assert!(
        err.contains("__cmany_Box__pick") && err.contains("returns"),
        "{err}"
    );
    let mut param = u.clone();
    param.signatures[TWIN].ssa_params[1] = f64_at;
    let err = checked(&param).expect_err("the twin takes any, not f64");
    assert!(
        err.contains("__cmany_Box__pick") && err.contains("takes"),
        "{err}"
    );
}

/// An instance of a generic entry states the generic face with the
/// instance's type arguments in place, the class's parameters before
/// the method's own: `$$_<a>_<b>` names each, `$$anywv` makes every one
/// `any`; a twin's face stays all `any`, static or instance. A suffix
/// that names no arguments of the entry is refused, never read.
#[test]
fn an_instance_s_row_states_its_type_arguments() {
    let stated = [
        (
            "__cm_Box__pick$$_number_string",
            vec!["string", "number"],
            "string",
        ),
        ("__cm_Box__pick$$anywv", vec!["any", "any"], "any"),
        ("__cm_Box__first_get$$_number", vec![], "number"),
        ("__cm_Box__size_set$$_string", vec!["number"], "void"),
        ("__new_Box$$_number", vec![], "Box<number>"),
        ("__cm_Box__ctor$$_any", vec![], "void"),
        (
            "__cmany_Box__pick$$_number_string",
            vec!["any", "any"],
            "any",
        ),
        ("__smany_Box__make$$_number", vec!["any"], "any"),
        ("__sm_Box__make$$anywv", vec!["number"], "number"),
    ];
    let rows = |names: &[&str]| {
        let mut module = Module::default();
        for &name in names {
            module.funcs.push(Function::new(name, Type::Any));
        }
        let mut types: Vec<String> = Vec::new();
        let ids = (0..names.len()).map(|k| (k as u32, FuncId(k as u32)));
        let rows = crate::emit_sigs::rows_of(&module, &surface(), "init", ids, &mut |t| {
            types.push(t.to_string());
            types.len() as u32 - 1
        });
        rows.map(|r| (r, types))
    };
    let names: Vec<&str> = stated.iter().map(|(n, ..)| *n).collect();
    let (got, types) = rows(&names).expect("every instance states its face");
    let text = |t: u32| types[t as usize].as_str();
    for (s, (name, params, ret)) in got.iter().zip(&stated) {
        let said: Vec<&str> = s.params.iter().map(|&t| text(t)).collect();
        assert_eq!((&said, text(s.ret)), (params, *ret), "{name}");
    }
    for bad in [
        "__cm_Box__pick$$_number",
        "__cm_Box__pick$$_number_string_any",
        "__cm_Box__pick$$_Box_number__string",
        "__cm_Box__pick$$anyws",
        "__cm_Box__gone$$_number",
    ] {
        let err = rows(&[bad]).expect_err(bad);
        assert!(err.contains(bad), "{err}");
    }
}
