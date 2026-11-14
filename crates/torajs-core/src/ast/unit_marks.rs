//! Where each built-in declaration came from, and the conservative
//! unit mode (`TORAJS_UNIT_CONSERVATIVE=1`).
//!
//! A built-in module compiled apart from the program cannot know which of its exported
//! classes the program extends. The conservative mode compiles the whole program as one
//! still, but treats every class a unit module exports, and each ancestor of one, as open:
//! every method and accessor face it declares takes a vtable slot, a call through a
//! receiver of that static class reads the slot, and none of the unit modules'
//! declarations is dropped for being unreferenced. With the switch off none of the sets
//! below is filled.
//!
//! The opaque mode (`TORAJS_UNIT_OPAQUE=1`, on top of the conservative one) treats each
//! unit module's entries as a unit compiled apart would: whole-program decisions that read
//! their callers (the throw register's roles, sibling calls into incoming slots, field
//! pins, the number lane of a parameter, the closure lane of a fn-typed one) do not narrow
//! them. A unit always compiles so.

use super::{Ast, Expr, Stmt};
use std::collections::{HashMap, HashSet};

pub mod stub;
pub mod tags;

/// Each declaration a built-in module landed → that module's name
/// (`events`, `internal/buffer`).
pub(crate) type BuiltinDecls = HashMap<String, String>;

/// The built-in modules a unit would be compiled from.
const UNIT_MODULES: [&str; 5] = [
    "events",
    "internal/buffer",
    "stream",
    "stream/promises",
    "http",
];

/// The name of the unit the injected `Error` hierarchy compiles to: it
/// has no module source, and its symbols are named `__tb_error__`.
pub const ERROR_UNIT: &str = "error";

/// What a unit is compiled from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnitSource {
    /// The source of the built-in module the unit is named after.
    Module,
    /// The `Error` hierarchy the class injection synthesizes, every
    /// class of it, each class's prologue an init of its own.
    ErrorHierarchy,
}

/// The built-in module compiled on its own as a unit: its name
/// (`events`), the count of class tags the units before it hold, and
/// what it is compiled from.
#[derive(Debug, Clone)]
pub struct UnitSpec {
    pub module: String,
    pub tag_base: u32,
    pub source: UnitSource,
}

impl UnitSpec {
    /// The unit `name` names: [`ERROR_UNIT`] the injected hierarchy,
    /// any other name the built-in module of that name.
    pub fn named(name: &str, tag_base: u32) -> UnitSpec {
        let source = if name == ERROR_UNIT {
            UnitSource::ErrorHierarchy
        } else {
            UnitSource::Module
        };
        UnitSpec {
            module: name.to_string(),
            tag_base,
            source,
        }
    }

    /// The function a class's prologue lowers to when the unit splits
    /// it by class: `__tb_error__init_<class>`.
    pub fn class_init_name(&self, class: &str) -> String {
        format!("{}_{class}", self.init_name())
    }

    /// Whether `name` is the init of one class's prologue: only a unit
    /// whose source is the injected hierarchy has such inits.
    pub fn is_class_init(&self, name: &str) -> bool {
        self.source == UnitSource::ErrorHierarchy
            && (name.strip_prefix(&self.init_name())).is_some_and(|r| r.starts_with('_'))
    }

    /// The prefix of the symbols the unit names for itself:
    /// `__tb_<module>__`, a `/` in the module's name spelled `_`.
    pub fn prefix(&self) -> String {
        format!("__tb_{}__", self.module.replace('/', "_"))
    }

    /// The name of the function its top level lowers to.
    pub fn init_name(&self) -> String {
        format!("{}init", self.prefix())
    }
}

#[derive(Debug, Clone, Default)]
pub struct UnitMarks {
    /// The unit being compiled, set by the caller before the walk; a
    /// unit compiles under the conservative mode whatever the switch says.
    pub unit: Option<UnitSpec>,
    /// Whether the conservative mode is on; read once, before the walk.
    pub on: bool,
    /// The class declarations (`decl_id`) a unit module exports.
    pub exported: HashSet<u32>,
    /// Whether the entries of the unit modules are opaque to the rest of the
    /// program (`TORAJS_UNIT_OPAQUE=1`, or a unit); read once, with `on`.
    pub opaque: bool,
    /// The functions and classes the unit being compiled exports, by their names
    /// in its source; under the opaque mode outside a unit, those every unit
    /// module exports.
    pub faces: HashSet<String>,
    /// The open classes: those `exported` names and their ancestors.
    pub open: HashSet<String>,
    /// Whether a slot call through an open class calls its `__vd_`
    /// declaration (`TORAJS_VD_ALIAS=1`, or a unit); read once, with `on`.
    pub vd: bool,
    /// The tags a precompiled unit fixed (`TORAJS_UNIT_TAGS`); read once, with `on`.
    pub tags: Option<std::rc::Rc<tags::UnitTags>>,
    /// Linking the injected hierarchy from its unit (`TORAJS_BUILTIN_UNITS=error`).
    pub stub: stub::ErrorStub,
}

/// Only the literal `1` turns the mode on; a mistyped switch reads as off.
pub(crate) fn switch() -> bool {
    std::env::var("TORAJS_UNIT_CONSERVATIVE").as_deref() == Ok("1")
}

/// Whether `TORAJS_VD_ALIAS=1` asks for the `__vd_` calls: only the
/// literal `1` does, and only under the conservative mode (`on`); asked
/// for without it, the build stops instead of reading the switch as off.
pub(crate) fn vd_switch(on: bool) -> Result<bool, String> {
    let vd = std::env::var("TORAJS_VD_ALIAS").as_deref() == Ok("1");
    if vd && !on {
        return Err("TORAJS_VD_ALIAS=1 needs TORAJS_UNIT_CONSERVATIVE=1".to_string());
    }
    Ok(vd)
}

/// Whether `TORAJS_UNIT_OPAQUE=1` asks for the opaque mode: only the
/// literal `1` does, and only under the conservative mode (`on`); asked
/// for without it, the build stops instead of reading the switch as off.
pub(crate) fn opaque_switch(on: bool) -> Result<bool, String> {
    let opaque = std::env::var("TORAJS_UNIT_OPAQUE").as_deref() == Ok("1");
    if opaque && !on {
        return Err("TORAJS_UNIT_OPAQUE=1 needs TORAJS_UNIT_CONSERVATIVE=1".to_string());
    }
    Ok(opaque)
}

impl UnitMarks {
    /// Whether the function `name` is an entry of a unit module code
    /// outside it may call: an exported function, or a member of an
    /// open class (twins included); never outside the opaque mode.
    pub fn is_entry(&self, name: &str) -> bool {
        self.opaque && (self.faces.contains(name) || self.open.iter().any(|c| is_member(name, c)))
    }
}

/// What `name` spells after `prefix` and `class`, when it starts so.
fn after<'a>(name: &'a str, prefix: &str, class: &str) -> Option<&'a str> {
    name.strip_prefix(prefix)?.strip_prefix(class)
}

/// Whether `name` is the constructor of `class`, or a twin of it.
pub fn is_ctor(name: &str, class: &str) -> bool {
    ["__new_", "__ctorany_"]
        .iter()
        .any(|p| after(name, p, class).is_some_and(|r| r.is_empty() || r.starts_with('$')))
}

/// Whether `name` is a function the class `class` declares: a method,
/// generator method or accessor, a static member, the constructor, or a
/// twin of one.
pub fn is_member(name: &str, class: &str) -> bool {
    let member = ["__cm_", "__cm_gen_", "__sm_", "__cmany_", "__smany_"]
        .iter()
        .any(|p| after(name, p, class).is_some_and(|r| r.starts_with("__")));
    member || is_ctor(name, class)
}

/// Whether the top level of `ast` awaits (§16.2.1.5.3): a unit's init
/// is an ordinary function.
pub fn top_level_awaits(ast: &Ast) -> bool {
    super::desugar_async_ssa_gate::body_awaits(ast, &ast.stmts)
}

/// Whether the parser recorded `member` of the class declaration
/// `decl_id` as an async method.
pub fn async_method(ast: &Ast, decl_id: u32, is_static: bool, member: &super::PropKey) -> bool {
    let key = (decl_id, is_static, super::mangle_key(member).into_owned());
    ast.async_ssa.async_methods.contains(&key)
}

/// Whether the name `n` reads as `undefined`: the name itself, or the
/// per-type sentinel the parser spells an optional parameter's absent
/// value with.
pub fn names_undefined(n: &str) -> bool {
    n == "undefined" || n.starts_with(crate::ast::UNDEF_SLOT_MARKER)
}

/// The top-level function a generator method `member` of `class` is
/// hoisted to.
pub fn generator_method_fn(class: &str, member: &str) -> String {
    format!("{}{class}__{member}", super::GEN_METHOD_PREFIX)
}

/// The name of the built-in module at the virtual path `path`.
fn builtin_module(path: &std::path::Path) -> Option<&str> {
    path.to_str()?
        .strip_prefix(crate::modules::load_builtin::SCHEME)
}

/// Record what the built-in module at `path` exports; `section` is its
/// parsed body. Under the conservative mode, the classes a unit module
/// exports; for the unit being compiled, or for each unit module under
/// the opaque mode, its exported functions and classes by name.
pub(crate) fn note_exports(ast: &mut Ast, path: &std::path::Path, section: &[Stmt]) {
    let Some(module) = builtin_module(path) else {
        return;
    };
    let own = (ast.units.unit.as_ref()).is_some_and(|u| u.module == module);
    let marks = ast.units.on && (UNIT_MODULES.contains(&module) || own);
    if !own && !marks {
        return;
    }
    // outside a unit, the opaque mode takes every unit module's faces
    let faces = own || (marks && ast.units.opaque && ast.units.unit.is_none());
    for (name, class) in exported_decls(ast, section) {
        if let Some(id) = class.filter(|_| marks) {
            ast.units.exported.insert(id);
        }
        if faces {
            ast.units.faces.insert(name);
        }
    }
}

/// Record what the unit compiled from the injected hierarchy exports:
/// every class of `injected`, and the init of each one's prologue.
pub(crate) fn note_error_hierarchy(ast: &mut Ast, injected: &[Stmt]) {
    let Some(unit) = ast.units.unit.clone() else {
        return;
    };
    for s in injected {
        if let Stmt::ClassDecl { name, decl_id, .. } = s {
            ast.units.exported.insert(*decl_id);
            ast.units.faces.insert(name.clone());
            ast.units.faces.insert(unit.class_init_name(name));
        }
    }
}

/// The function and class declarations of `section` its exports name:
/// each one's name, and a class's `decl_id`.
fn exported_decls(ast: &Ast, section: &[Stmt]) -> Vec<(String, Option<u32>)> {
    let decls: HashMap<&str, Option<u32>> = (section.iter())
        .map(|s| match s {
            Stmt::ExportDecl { inner: Some(s), .. } => &**s,
            s => s,
        })
        .filter_map(|s| match s {
            Stmt::ClassDecl { name, decl_id, .. } => Some((name.as_str(), Some(*decl_id))),
            Stmt::FnDecl { name, .. } => Some((name.as_str(), None)),
            _ => None,
        })
        .collect();
    let mut out = Vec::new();
    for s in section {
        let Stmt::ExportDecl {
            inner,
            named,
            default_expr,
            source: None,
            ..
        } = s
        else {
            continue;
        };
        let own = match inner.as_deref() {
            Some(Stmt::ClassDecl { name, .. } | Stmt::FnDecl { name, .. }) => Some(name.clone()),
            _ => None,
        };
        let default = (*default_expr).and_then(|e| match ast.get_expr(e) {
            Expr::Ident(n) => Some(n.clone()),
            _ => None,
        });
        let names = named.iter().map(|(n, _)| n.clone()).chain(default);
        for n in own.into_iter().chain(names) {
            if let Some(&class) = decls.get(n.as_str()) {
                out.push((n, class));
            }
        }
    }
    out
}

/// The declarations of `builtin_decls` outside every unit module, when
/// the mode is on; `None` when it is off.
pub(crate) fn outside_units(ast: &Ast, builtin_decls: &BuiltinDecls) -> Option<BuiltinDecls> {
    ast.units.on.then(|| {
        (builtin_decls.iter())
            .filter(|(_, m)| !UNIT_MODULES.contains(&m.as_str()))
            .map(|(n, m)| (n.clone(), m.clone()))
            .collect()
    })
}

/// Settle the open classes: each class whose declaration a unit module
/// exports, and every ancestor of one.
pub(super) fn settle_open(
    ast: &mut Ast,
    classes: &[super::desugar_classes_super::ClassIndexEntry],
    parents: &HashMap<String, Option<String>>,
) {
    if ast.units.exported.is_empty() {
        return;
    }
    let mut open = HashSet::new();
    for (_, name, .., id) in classes {
        if !ast.units.exported.contains(id) {
            continue;
        }
        let mut cur = Some(name.clone());
        while let Some(c) = cur {
            if !open.insert(c.clone()) {
                break;
            }
            cur = parents.get(&c).cloned().flatten();
        }
    }
    ast.units.open = open;
}

/// Add to `slots` every method name an open class declares, keeping it
/// sorted and free of repeats.
pub(super) fn open_slots(
    open: &HashSet<String>,
    method_owners: &HashMap<String, Vec<String>>,
    slots: &mut Vec<String>,
) {
    if open.is_empty() {
        return;
    }
    let declared = (method_owners.iter())
        .filter(|(_, owners)| owners.iter().any(|c| open.contains(c)))
        .map(|(n, _)| n.clone());
    slots.extend(declared);
    slots.sort();
    slots.dedup();
}

#[cfg(test)]
mod tests {
    use super::{ERROR_UNIT, UnitMarks, UnitSource, UnitSpec, is_ctor, is_member};

    #[test]
    fn only_the_hierarchy_unit_splits_its_prologue_by_class() {
        let error = UnitSpec::named(ERROR_UNIT, 0);
        assert_eq!(error.source, UnitSource::ErrorHierarchy);
        assert_eq!(
            error.class_init_name("TypeError"),
            "__tb_error__init_TypeError"
        );
        assert!(error.is_class_init("__tb_error__init_TypeError"));
        assert!(!error.is_class_init("__tb_error__init"));
        assert!(!error.is_class_init("__tb_error__initX"));
        let events = UnitSpec::named("events", 0);
        assert_eq!(events.source, UnitSource::Module);
        assert!(!events.is_class_init("__tb_events__init_EventEmitter"));
    }

    #[test]
    fn members_of_a_class_and_not_of_its_namesakes() {
        for name in [
            "__cm_EventEmitter__emit",
            "__cm_gen_EventEmitter__entries",
            "__sm_EventEmitter__listenerCount",
            "__cmany_EventEmitter__on",
            "__new_EventEmitter",
            "__new_EventEmitter$$anyw",
            "__ctorany_EventEmitter",
        ] {
            assert!(is_member(name, "EventEmitter"), "{name}");
        }
        for name in [
            "__cm_EventEmitterX__emit",
            "__cm_gen_EventEmitterX__entries",
            "__new_EventEmitterX",
            "__cm_Event__emit",
            "__cm_gen_Event__emit",
            "EventEmitter",
        ] {
            assert!(!is_member(name, "EventEmitter"), "{name}");
        }
    }

    #[test]
    fn a_generator_method_of_a_class_whose_name_starts_gen() {
        assert!(is_member("__cm_gen_X__m", "gen_X"));
        assert!(is_member("__cm_gen_X__m", "X"));
        assert!(!is_member("__cm_gen_X__m", "gen"));
    }

    #[test]
    fn constructors_and_their_twins_only() {
        assert!(is_ctor("__new_Readable", "Readable"));
        assert!(is_ctor("__new_Readable$$anywv", "Readable"));
        assert!(is_ctor("__ctorany_Readable", "Readable"));
        assert!(!is_ctor("__cm_Readable__read", "Readable"));
        assert!(!is_ctor("__new_ReadableState", "Readable"));
    }

    #[test]
    fn entries_only_under_the_opaque_mode() {
        let mut marks = UnitMarks::default();
        marks.faces.insert("once".into());
        marks.open.insert("EventEmitter".into());
        assert!(!marks.is_entry("once"));
        marks.opaque = true;
        assert!(marks.is_entry("once"));
        assert!(marks.is_entry("__cm_EventEmitter__on"));
        assert!(!marks.is_entry("onceX"));
        assert!(!marks.is_entry("__cm_Other__on"));
    }
}
