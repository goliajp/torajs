//! Linking the injected `Error` hierarchy from its unit
//! (`TORAJS_BUILTIN_UNITS=error`): the unit tr carries, compiled with
//! it, or under `TORAJS_UNIT_DIR=<dir>` the [`ERROR_UNIT_FILE`] in
//! `<dir>` that `tr debug unit error --out` wrote.
//!
//! The class injection still decides which classes the program needs,
//! but lands each as a stub: the class with its fields and the
//! parameters of its constructor and static method, and no bodies. The
//! functions a stub class declares lower to declarations the unit
//! defines, each class takes the unit's tag, and main calls the unit's
//! init of each class (its key's `init.<C>` member), `Error`'s first, in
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
//!
//! `TORAJS_BUILTIN_UNITS=error,streams` hands the streams unit in
//! `<dir>` to the link after the hierarchy's, in a program that takes
//! the hierarchy's stubs; no stream class lands as a stub.

use std::rc::Rc;
use std::sync::Arc;

use super::tags::UnitTags;

/// The file name of the hierarchy's unit in `TORAJS_UNIT_DIR`.
pub const ERROR_UNIT_FILE: &str = "error.unit";

/// SHA-256 over the sources that define the hierarchy's unit, as this
/// compiler was built from them (the build script lists them): the
/// source hash in the header of a unit this compiler emits, and the
/// one a unit must carry for this compiler to link it.
pub const ERROR_UNIT_SOURCES: [u8; 32] =
    include!(concat!(env!("OUT_DIR"), "/error_unit_sources.rs"));

/// The part one unit of injected classes takes in a build.
#[derive(PartialEq, Debug, Clone, Default)]
pub struct UnitStub {
    /// The unit tr carries for the target compiled for,
    /// set by the caller before the walk; `None` when it carries none.
    pub carried: Option<&'static [u8]>,
    /// The tags of the unit, when the switch asks for it; for the
    /// streams unit, joined with the hierarchy's ([`UnitTags::after`]).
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
    /// The program needs no class of the hierarchy. For the streams
    /// unit, always: none of its classes lands as a stub.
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

impl UnitStub {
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

    /// Record `outcome`, and print it under `TORAJS_UNIT_STUB_DIAG=1`
    /// as the unit `unit`'s.
    pub(crate) fn settle(&mut self, unit: &str, outcome: Outcome) {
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
            eprintln!("unit-stub {unit}: {text}");
        }
        self.outcome = Some(outcome);
    }
}

/// Whether the function `name` is one class's init of the injected
/// hierarchy: in its unit, or in a program that splits its prologue as
/// that unit's.
pub fn is_class_init(units: &super::UnitMarks, name: &str) -> bool {
    (units.unit.as_ref()).is_some_and(|u| u.is_class_init(name)) || units.error_stub().is_init(name)
}

/// The unit's init of the stub class `class`.
pub fn init_name(class: &str) -> String {
    super::UnitSpec::named(super::ERROR_UNIT, 0).class_init_name(class)
}

/// Whether the function `name` is one class's init of the hierarchy's
/// unit; a name not spelled as a module member is ruled out before any
/// key is computed.
pub fn is_error_class_init(name: &str) -> bool {
    name.starts_with(crate::modules::symbol::MEMBER_HEAD)
        && super::UnitSpec::named(super::ERROR_UNIT, 0).is_class_init(name)
}

/// Read the units `TORAJS_BUILTIN_UNITS` asks for into `request` and
/// `bytes` of `stubs`, once; all stay `None` when it is unset or empty.
/// `error` asks for the hierarchy's unit: the one in `TORAJS_UNIT_DIR`
/// when that is set, else the one tr carries (`carried`).
/// `error,streams` asks for the streams unit next to it, both from
/// `TORAJS_UNIT_DIR`; no class of the streams unit lands as a stub, so
/// it comes out unused, and its `request` holds the tags of both. No
/// unit to read, one that does not read as the one asked for, one
/// compiled from other sources than this compiler's
/// ([`ERROR_UNIT_SOURCES`], [`streams_unit_sources`]), a streams unit
/// whose tags do not follow the hierarchy's ([`UnitTags::after`]), or
/// unit tags (`tags`) of a unit other than the hierarchy's, stop the
/// build instead of reading the switch as off.
pub(crate) fn read_env(stubs: &mut [UnitStub; 2], tags: Option<&UnitTags>) -> Result<(), String> {
    let units = match std::env::var("TORAJS_BUILTIN_UNITS") {
        Ok(v) if !v.is_empty() => v,
        _ => return Ok(()),
    };
    let with_streams = match units.as_str() {
        super::ERROR_UNIT => false,
        "error,streams" => true,
        _ => {
            return Err(format!(
                "TORAJS_BUILTIN_UNITS: `{units}` names no units a program links; \
                 `error` and `error,streams` do"
            ));
        }
    };
    let dir = std::env::var("TORAJS_UNIT_DIR").ok();
    let dir = dir.as_deref().filter(|d| !d.is_empty());
    let [error, streams] = stubs;
    let (unit, bytes) = match dir {
        Some(dir) => from_dir(dir, &HIERARCHY)?,
        None if with_streams => {
            return Err(
                "TORAJS_BUILTIN_UNITS=error,streams: TORAJS_UNIT_DIR names the directory \
                 that holds both units"
                    .to_string(),
            );
        }
        None => from_carried(error.carried)?,
    };
    let next = (dir.filter(|_| with_streams))
        .map(|dir| {
            let (next, bytes) = from_dir(dir, &STREAMS)?;
            Ok::<_, String>((next.after(&unit)?, bytes))
        })
        .transpose()?;
    if let Some(t) = tags.filter(|t| t.module != super::ERROR_UNIT) {
        let m = &t.module;
        return Err(format!(
            "TORAJS_UNIT_TAGS names the unit `{m}`, TORAJS_BUILTIN_UNITS the `error` unit"
        ));
    }
    error.request = Some(Rc::new(unit));
    error.bytes = Some(bytes);
    if let Some((unit, bytes)) = next {
        streams.request = Some(Rc::new(unit));
        streams.bytes = Some(bytes);
        streams.settle(super::STREAMS_UNIT, Outcome::Unused);
    }
    Ok(())
}

impl UnitStub {
    /// Read the hierarchy's unit tr carries (`carried`) into `request`
    /// and `bytes`, for a unit compiled against it: no switch is read,
    /// and a tr that carries none stops the compile instead of
    /// compiling the hierarchy into the unit.
    pub(crate) fn request_carried(&mut self) -> Result<(), String> {
        let (unit, bytes) = from_carried(self.carried)?;
        self.request = Some(Rc::new(unit));
        self.bytes = Some(bytes);
        Ok(())
    }
}

/// The unit tr carries (`carried`), which the compile of tr checked.
fn from_carried(carried: Option<&'static [u8]>) -> Result<(UnitTags, Arc<[u8]>), String> {
    let Some(bytes) = carried else {
        return Err(
            "TORAJS_BUILTIN_UNITS=error: this tr carries no `error` unit for the target; \
             TORAJS_UNIT_DIR names a directory that holds one"
                .to_string(),
        );
    };
    let unit = UnitTags::accepted(bytes).map_err(|e| format!("the carried unit: {e}"))?;
    Ok((unit, bytes.into()))
}

/// A unit read from `TORAJS_UNIT_DIR`.
struct UnitFile {
    module: &'static str,
    file: &'static str,
    /// What the unit holds, as a diagnostic names it.
    holds: &'static str,
    /// The source hash the unit's header must carry.
    sources: fn() -> [u8; 32],
}

const HIERARCHY: UnitFile = UnitFile {
    module: super::ERROR_UNIT,
    file: ERROR_UNIT_FILE,
    holds: "hierarchy",
    sources: || ERROR_UNIT_SOURCES,
};

const STREAMS: UnitFile = UnitFile {
    module: super::STREAMS_UNIT,
    file: "streams.unit",
    holds: "streams",
    sources: streams_unit_sources,
};

/// SHA-256 of the source this compiler compiles the streams unit from,
/// as the header of a streams unit it emits records it.
fn streams_unit_sources() -> [u8; 32] {
    torajs_crypto::sha2::sha256(super::streams_source().0.as_bytes())
}

/// The unit `of` in the directory `dir`.
fn from_dir(dir: &str, of: &UnitFile) -> Result<(UnitTags, Arc<[u8]>), String> {
    let path = std::path::Path::new(dir).join(of.file);
    let shown = path.display();
    let bytes = std::fs::read(&path).map_err(|e| format!("TORAJS_UNIT_DIR `{shown}`: {e}"))?;
    let unit = UnitTags::of(&bytes).map_err(|e| format!("TORAJS_UNIT_DIR `{shown}`: {e}"))?;
    if unit.module != of.module {
        let m = &unit.module;
        return Err(format!("TORAJS_UNIT_DIR `{shown}` holds the unit `{m}`"));
    }
    if torajs_unit::header_source_hash(&bytes) != Some((of.sources)()) {
        return Err(format!(
            "TORAJS_UNIT_DIR `{shown}` was compiled from other sources of the {} than this tr",
            of.holds
        ));
    }
    Ok((unit, bytes.into()))
}

#[cfg(test)]
mod tests {
    use super::{UnitStub, init_name, is_error_class_init};

    #[test]
    fn a_stub_class_declares_its_members_and_its_init_only() {
        let mut stub = UnitStub::default();
        stub.add_class("Error");
        stub.add_class("TypeError");
        assert!(!stub.declares("__new_TypeError"));
        assert!(stub.is_init(&init_name("TypeError")));
        stub.outcome = Some(super::Outcome::Stub);
        for name in [
            "__new_TypeError",
            "__cm_TypeError__ctor",
            "__sm_Error__isError",
            "__new_Error$$anyw",
            init_name("Error").as_str(),
            init_name("TypeError").as_str(),
        ] {
            assert!(stub.declares(name), "{name}");
        }
        let unit_init = crate::ast::unit_marks::UnitSpec::named("error", 0).init_name();
        for name in [
            "__new_RangeError",
            init_name("RangeError").as_str(),
            unit_init.as_str(),
            "__new_ErrorX",
            "main",
        ] {
            assert!(!stub.declares(name), "{name}");
        }
        assert_eq!(
            init_name("URIError"),
            "__tmr.error.76d2739757769147.init.URIError"
        );
        assert!(is_error_class_init(&init_name("URIError")));
        assert!(!is_error_class_init(&unit_init));
        assert!(!is_error_class_init(
            "__tm.error.76d2739757769147.init.URIError"
        ));
        assert!(!is_error_class_init("__cm_URIError__ctor"));
    }
}
