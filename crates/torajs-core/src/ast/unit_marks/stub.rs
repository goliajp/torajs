//! Linking the injected `Error` hierarchy from its unit
//! (`TORAJS_BUILTIN_UNITS=error`, `TORAJS_UNIT_DIR=<dir>` holding the
//! [`ERROR_UNIT_FILE`] `tr debug unit error --out` wrote).
//!
//! The class injection still decides which classes the program needs,
//! but lands each as a stub: the class with its fields and the
//! parameters of its constructor and static method, and no bodies. The
//! functions a stub class declares lower to declarations the unit
//! defines, each class takes the unit's tag, and main calls the unit's
//! init of each class (`__tb_error__init_<C>`), `Error`'s first, in
//! place of the program's own prologue statements about it. The
//! classes are the unit's entries, so the rest of the program compiles
//! as it does against the whole hierarchy under the opaque mode.
//!
//! That whole program (`TORAJS_UNIT_OPAQUE=1` with `TORAJS_UNIT_TAGS`
//! naming the unit) splits its prologue the same way, its inits its
//! own, and decides nothing about its own functions from the bodies of
//! the unit's (`Module::unit_code`): they may throw, are never inlined
//! or entered by a sibling call, and stand aside while the release and
//! hold scans run; every instance of their classes reaches the runtime.
//! `tr debug unit-diff --stub` compares the two.
//!
//! A program that declares one of the hierarchy's names at its top
//! level, or declares a class that extends one of its classes, falls
//! back to the classes compiled from source, as with the switch off.
//! `TORAJS_UNIT_STUB_DIAG=1` prints how each program came out.

use std::rc::Rc;
use std::sync::Arc;

use super::tags::UnitTags;

/// The file name of the hierarchy's unit in `TORAJS_UNIT_DIR`.
pub const ERROR_UNIT_FILE: &str = "error.unit";

#[derive(Debug, Clone, Default)]
pub struct ErrorStub {
    /// The tags of the hierarchy's unit, when the switch asks for it.
    pub request: Option<Rc<UnitTags>>,
    /// The unit's bytes, read once with `request`: the link places
    /// the code of these, whatever the file holds by then.
    pub bytes: Option<Arc<[u8]>>,
    /// How the injection came out under the switch; `None` with it off.
    pub outcome: Option<Outcome>,
    /// The injected classes whose prologue statements run in an init
    /// of each class, as the unit's do, `Error` first: the stubs, or
    /// the classes of a program compiled whole against the unit.
    pub classes: Vec<String>,
    /// The init of each of `classes`, in the same order.
    inits: Vec<String>,
    /// The program's top-level statements about one of `classes` that
    /// the unit's init of it runs (`Object.defineProperty(...)`).
    pub moved: Vec<crate::ast::ExprId>,
}

/// How the injection came out under the switch.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    /// The program needs no class of the hierarchy.
    Unused,
    /// The classes the program needs landed as stubs.
    Stub,
    /// The program declares this name of the hierarchy at its top
    /// level: every class compiles from source.
    Declares(String),
    /// A class of the program extends this class of the hierarchy:
    /// every class compiles from source.
    Extends(String),
}

impl ErrorStub {
    /// Whether the classes landed as stubs.
    pub fn linked(&self) -> bool {
        self.outcome == Some(Outcome::Stub)
    }

    /// Whether the function `name` is one the unit defines for a stub
    /// class: a member of the class (twins included) or its init.
    pub fn declares(&self, name: &str) -> bool {
        self.linked() && self.is_unit_code(name)
    }

    /// Whether the function `name` is the unit's for one of `classes`,
    /// declared or compiled in its place: a member, the boxed entry of
    /// one, or an init.
    pub fn is_unit_code(&self, name: &str) -> bool {
        let name = name.strip_prefix("__boxed_").unwrap_or(name);
        (self.classes.iter()).any(|c| super::is_member(name, c)) || self.is_init(name)
    }

    /// Whether the function `name` is the init of one of `classes`.
    pub fn is_init(&self, name: &str) -> bool {
        self.inits.iter().any(|i| i == name)
    }

    /// Add `class` to `classes`, its init with it.
    pub(crate) fn add_class(&mut self, class: &str) {
        self.classes.push(class.to_string());
        self.inits.push(init_name(class));
    }

    /// Record `outcome`, and print it under `TORAJS_UNIT_STUB_DIAG=1`.
    pub(crate) fn settle(&mut self, outcome: Outcome) {
        if self.request.is_none() {
            return;
        }
        if std::env::var("TORAJS_UNIT_STUB_DIAG").as_deref() == Ok("1") {
            let text = match &outcome {
                Outcome::Unused => "unused".to_string(),
                Outcome::Stub => format!("stub {}", self.classes.join(",")),
                Outcome::Declares(n) => format!("fallback declares {n}"),
                Outcome::Extends(n) => format!("fallback extends {n}"),
            };
            eprintln!("unit-stub error: {text}");
        }
        self.outcome = Some(outcome);
    }
}

/// Whether the function `name` is one class's init of the injected
/// hierarchy: in its unit, or in a program that splits its prologue as
/// that unit's.
pub fn is_class_init(units: &super::UnitMarks, name: &str) -> bool {
    (units.unit.as_ref()).is_some_and(|u| u.is_class_init(name)) || units.stub.is_init(name)
}

/// The unit's init of the stub class `class`.
pub fn init_name(class: &str) -> String {
    super::UnitSpec::named(super::ERROR_UNIT, 0).class_init_name(class)
}

impl ErrorStub {
    /// Read the hierarchy's unit `TORAJS_BUILTIN_UNITS` asks for into
    /// `request` and `bytes`, once; both stay `None` when it is unset
    /// or empty. Only `error` names a unit a program links so far. A
    /// unit directory that holds no readable hierarchy unit, or unit
    /// tags (`tags`) of another unit, stop the build instead of reading
    /// the switch as off.
    pub(crate) fn read_env(&mut self, tags: Option<&UnitTags>) -> Result<(), String> {
        if let Some((unit, bytes)) = from_env(tags)? {
            self.request = Some(Rc::new(unit));
            self.bytes = Some(bytes.into());
        }
        Ok(())
    }
}

fn from_env(tags: Option<&UnitTags>) -> Result<Option<(UnitTags, Vec<u8>)>, String> {
    let units = match std::env::var("TORAJS_BUILTIN_UNITS") {
        Ok(v) if !v.is_empty() => v,
        _ => return Ok(None),
    };
    if units != super::ERROR_UNIT {
        return Err(format!(
            "TORAJS_BUILTIN_UNITS: `{units}` is not a unit a program links; only `error` is"
        ));
    }
    let dir = match std::env::var("TORAJS_UNIT_DIR") {
        Ok(d) if !d.is_empty() => d,
        _ => return Err("TORAJS_BUILTIN_UNITS=error needs TORAJS_UNIT_DIR".to_string()),
    };
    let path = std::path::Path::new(&dir).join(ERROR_UNIT_FILE);
    let shown = path.display();
    let bytes = std::fs::read(&path).map_err(|e| format!("TORAJS_UNIT_DIR `{shown}`: {e}"))?;
    let unit = UnitTags::of(&bytes).map_err(|e| format!("TORAJS_UNIT_DIR `{shown}`: {e}"))?;
    if unit.module != super::ERROR_UNIT {
        let m = &unit.module;
        return Err(format!("TORAJS_UNIT_DIR `{shown}` holds the unit `{m}`"));
    }
    if let Some(t) = tags.filter(|t| t.module != super::ERROR_UNIT) {
        let m = &t.module;
        return Err(format!(
            "TORAJS_UNIT_TAGS names the unit `{m}`, TORAJS_BUILTIN_UNITS the `error` unit"
        ));
    }
    Ok(Some((unit, bytes)))
}

#[cfg(test)]
mod tests {
    use super::{ErrorStub, init_name};

    #[test]
    fn a_stub_class_declares_its_members_and_its_init_only() {
        let mut stub = ErrorStub::default();
        stub.add_class("Error");
        stub.add_class("TypeError");
        assert!(!stub.declares("__new_TypeError"));
        assert!(stub.is_init("__tb_error__init_TypeError"));
        stub.outcome = Some(super::Outcome::Stub);
        for name in [
            "__new_TypeError",
            "__cm_TypeError__ctor",
            "__sm_Error__isError",
            "__new_Error$$anyw",
            "__tb_error__init_Error",
            "__tb_error__init_TypeError",
        ] {
            assert!(stub.declares(name), "{name}");
        }
        for name in [
            "__new_RangeError",
            "__tb_error__init_RangeError",
            "__tb_error__init",
            "__new_ErrorX",
            "main",
        ] {
            assert!(!stub.declares(name), "{name}");
        }
        assert_eq!(init_name("URIError"), "__tb_error__init_URIError");
    }
}
