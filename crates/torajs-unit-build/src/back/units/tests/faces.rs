//! Signature rows: the annotations they state are the declaration's
//! the function compiled from, they read back as written, and the
//! link's check refuses a row altered after the fact.

use torajs_core::ssa::{FuncId, Function, Module, Type};
use torajs_unit as fmt;
use torajs_unit::UnitView;

use super::super::check;
use super::sample;
use crate::emit_sigs::Decls;
use crate::surface::Surface;

/// Declarations as the desugar and the monomorphization leave a class
/// `Box`'s members: a receiver first, a parameter and a result that
/// write no annotation, an any twin, a clone the checker widened, a
/// factory, and a name declared twice.
const DECLS: &str = "function __cm_Box__size_get(__this: Box): number {}
function __cm_Box__size_set(__this: Box, n: number): void {}
function __cm_Box__raw(__this: Box, x) {}
function __cmany_Box__pick(__this: any, u: any, t: any): any {}
function __cm_Box__pick$$anyw2s(__this: Box, u: number, t: any): Box<number, string> {}
function __new_Box(n: number): Box {}
function twice(): void {}
function twice(): void {}
";

/// An entry: its name, SSA parameters and result, and the parameter
/// and result annotations its row states.
type Entry = (
    &'static str,
    Vec<Type>,
    Type,
    Vec<&'static str>,
    &'static str,
);

/// The functions a program calls by name, the boxed adapter of the twin
/// and the inits among them.
fn entries() -> Vec<Entry> {
    use Type::{Any, F64, Ptr, Void};
    vec![
        ("__cm_Box__size_get", vec![Ptr], F64, vec!["Box"], "number"),
        (
            "__cm_Box__size_set",
            vec![Ptr, F64],
            Void,
            vec!["Box", "number"],
            "void",
        ),
        ("__cm_Box__raw", vec![Ptr, Any], Void, vec!["Box", ""], ""),
        (
            "__cmany_Box__pick",
            vec![Any, Any, Any],
            Any,
            vec!["any", "any", "any"],
            "any",
        ),
        (
            "__boxed___cmany_Box__pick",
            vec![Any, Any, Any],
            Any,
            vec!["any", "any", "any"],
            "any",
        ),
        (
            "__cm_Box__pick$$anyw2s",
            vec![Ptr, F64, Any],
            Ptr,
            vec!["Box", "number", "any"],
            "Box<number|string>",
        ),
        ("__new_Box", vec![F64], Ptr, vec!["number"], "Box"),
        ("init", vec![], Void, vec![], "void"),
        ("init_Box", vec![], Void, vec![], "void"),
    ]
}

/// The index of `__cmany_Box__pick` in [`entries`].
const TWIN: usize = 3;

fn decls() -> Decls {
    let surface = Surface::parse(&[DECLS]).expect("the declarations parse");
    Decls::of(&surface.ast)
}

/// The rows of the functions `names`, and the type spellings they index.
fn rows(names: &[&str]) -> Result<(Vec<fmt::Signature>, Vec<String>), String> {
    let mut module = Module::default();
    for &name in names {
        module.funcs.push(Function::new(name, Type::Any));
    }
    let mut types: Vec<String> = Vec::new();
    let ids = (0..names.len()).map(|k| (k as u32, FuncId(k as u32)));
    let rows = crate::emit_sigs::rows_of(&module, &decls(), "init", ids, &mut |t| {
        types.push(t.to_string());
        types.len() as u32 - 1
    });
    rows.map(|r| (r, types))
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
    let rows = crate::emit_sigs::rows_of(&module, &decls(), "init", ids, &mut ty)
        .expect("a declaration states every face");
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
/// state each declaration's annotations as written: every parameter,
/// the receiver too, an empty one where none is written, a boxed
/// adapter its body's, a widened clone its own, an init none.
#[test]
fn signature_rows_state_the_declarations_and_read_back() {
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

/// A name no declaration states, or more than one does, has no face.
#[test]
fn an_entry_without_one_declaration_is_named() {
    for bad in ["__cmany_Box__gone", "__boxed___cm_Box__gone", "twice"] {
        let err = rows(&[bad]).expect_err(bad);
        let body = bad.strip_prefix("__boxed_").unwrap_or(bad);
        assert!(err.contains(body), "{err}");
    }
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
