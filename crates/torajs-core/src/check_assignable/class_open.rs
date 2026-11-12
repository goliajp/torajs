//! Noting that a value of a class type may be an instance of a class the
//! crossings do not name.
//!
//! An `any` value admitted where a class type is expected may be an
//! instance of any class. So may a value of an object type admitted into
//! a class type once some class instance or `any` value was admitted into
//! an object type: the object may be that instance. An object type
//! admitted into a class type alone is no such value (a constructor
//! builds its instance from a literal of its fields' types). Once either
//! holds, a store of an any-lane value into one class's field may be read
//! through every class type (`ast::named_prop_census::shadow_names::classed`).

use std::cell::Cell;
use std::collections::{BTreeMap, BTreeSet, HashMap};

use super::class_crossing::names_class;
use crate::check::Type;

thread_local! {
    // gathers over one check round, like the class crossings
    static FLAGS: Cell<Flags> = const { Cell::new(Flags::NONE) };
}

/// What the round's admissions let stand behind a class type besides
/// the classes the crossings name.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Flags {
    /// the program declares a class: without one no store is keyed by
    /// a class, and nothing is noted
    active: bool,
    /// an `any` value where a class type (or a type parameter) is expected
    any_into_class: bool,
    /// a value of an object type where a class type is expected
    object_into_class: bool,
    /// a class instance or an `any` value where an object type is expected
    into_object: bool,
    /// a class instance where another class type is expected whose
    /// methods spell their parameters or return otherwise
    methods: bool,
}

impl Flags {
    const NONE: Flags = Flags {
        active: false,
        any_into_class: false,
        object_into_class: false,
        into_object: false,
        methods: false,
    };

    fn open(&self) -> bool {
        self.any_into_class || self.methods || (self.object_into_class && self.into_object)
    }

    /// What either of `self` and `other` lets stand behind a class type.
    pub(crate) fn or(self, other: Flags) -> Flags {
        Flags {
            active: self.active,
            any_into_class: self.any_into_class || other.any_into_class,
            object_into_class: self.object_into_class || other.object_into_class,
            into_object: self.into_object || other.into_object,
            methods: self.methods || other.methods,
        }
    }
}

/// Put `flags` back as the round's, answering what was noted until
/// now: a comparison that admits nothing (`class_crossing::quiet`), or
/// a union member that does not take the value, notes nothing.
pub(crate) fn replace(flags: Flags) -> Flags {
    FLAGS.replace(flags)
}

/// The round's flags as noted so far.
pub(crate) fn flags() -> Flags {
    FLAGS.get()
}

/// Note what the admission of `from` into `to` (an assignment, or a cast)
/// lets stand behind a class type, peeling the two types pairwise; the
/// fields of a class type are `class_structs`' when the caller has them.
#[inline]
pub(crate) fn note_open(to: &Type, from: &Type, class_structs: Option<&HashMap<String, Type>>) {
    if matches!(to, Type::Number | Type::String | Type::Boolean) {
        return;
    }
    let mut flags = FLAGS.get();
    if !flags.active || flags.open() {
        return;
    }
    pair(to, from, class_structs, &mut flags);
    FLAGS.set(flags);
}

/// [`note_open`] for a call passing values of the types `args` to a
/// function whose parameters are `params`.
pub(crate) fn note_args(args: &[Type], params: &[Type]) {
    let mut flags = FLAGS.get();
    if !flags.active || flags.open() {
        return;
    }
    pass((args, params), None, &mut flags);
    FLAGS.set(flags);
}

/// Note a crossing between classes whose shared methods disagree in
/// their signatures (`class_crossing::sigs`) when `disagree`.
pub(crate) fn note_methods(disagree: bool) {
    if disagree {
        let mut flags = FLAGS.get();
        flags.methods = true;
        FLAGS.set(flags);
    }
}

/// Whether the round runs over a program that declares a class.
#[inline]
pub(crate) fn active() -> bool {
    FLAGS.get().active
}

/// Start a round over a program that declares a class when `active`.
pub(crate) fn begin_round(active: bool) {
    FLAGS.set(Flags {
        active,
        ..Flags::NONE
    });
}

/// Whether some value of a class type may be an instance of a class the
/// crossings do not name, and the crossings noted so far this round.
pub(crate) fn seen() -> (bool, BTreeMap<String, BTreeSet<String>>) {
    (FLAGS.get().open(), super::class_crossing::noted())
}

/// [`seen`] by its size: whether it is open, and how many crossings.
/// Within a round both only grow.
pub(crate) fn size() -> (bool, usize) {
    (FLAGS.get().open(), super::class_crossing::noted_size())
}

fn pair(to: &Type, from: &Type, structs: Option<&HashMap<String, Type>>, flags: &mut Flags) {
    use Type as T;
    match (to, from) {
        (_, T::Any) => {
            flags.any_into_class |= mentions(to, &class_like);
            flags.into_object |= mentions(to, &object_like);
        }
        (T::Array(t), T::Array(f))
        | (T::Nullable(t, _), T::Nullable(f, _))
        | (T::Promise(t), T::Promise(f))
        | (T::MapIter(t), T::MapIter(f)) => pair(t, f, structs, flags),
        (T::Nullable(t, _), f) => pair(t, f, structs, flags),
        (t, T::Nullable(f, _)) => pair(t, f, structs, flags),
        (T::Map(k, v), T::Map(fk, fv)) | (T::Dict(k, v), T::Dict(fk, fv)) => {
            pair(k, fk, structs, flags);
            pair(v, fv, structs, flags);
        }
        (T::Union(ts), f) => ts.iter().for_each(|t| pair(t, f, structs, flags)),
        (t, T::Union(fs)) => fs.iter().for_each(|f| pair(t, f, structs, flags)),
        // a placeholder naming no class (an interface or a generic
        // alias closing its cycle, a builtin) is an object type: the
        // crossings name only classes
        (T::ClassRef(_), T::ClassRef(_)) => match (names_class(to), names_class(from)) {
            (true, true) | (false, false) => {}
            (false, true) => flags.into_object = true,
            (true, false) => flags.object_into_class = true,
        },
        // the fields a placeholder naming no class declares are not at
        // hand: each field value may stand where anything it names is
        // expected
        (T::ClassRef(_), T::Struct(fs)) if !names_class(to) => {
            fs.iter().for_each(|(_, f)| rest(to, f, flags));
        }
        (T::ClassRef(c), T::Struct(fs)) => {
            flags.object_into_class = true;
            match structs.and_then(|s| s.get(c)) {
                Some(T::Struct(ts)) => fields((ts, fs), structs, flags),
                _ => rest(to, from, flags),
            }
        }
        (T::Struct(ts), T::Struct(fs)) => fields((ts, fs), structs, flags),
        // a value of a placeholder naming no class is an object already:
        // whatever instance it holds was noted where it entered one
        (T::Struct(_), T::ClassRef(_)) => flags.into_object |= names_class(from),
        // whoever calls a `from` where a `to` is expected passes it what
        // `to`'s parameters take, and takes back what `from` returns
        (T::Function(tps, tr), T::Function(fps, fr)) => {
            pass((tps, fps), structs, flags);
            pair(tr, fr, structs, flags);
        }
        _ => rest(to, from, flags),
    }
}

/// Each argument of the types `args` against the parameter of `params`
/// that binds it, a rest parameter's element taking every one past it.
fn pass(
    (args, params): (&[Type], &[Type]),
    structs: Option<&HashMap<String, Type>>,
    flags: &mut Flags,
) {
    for i in 0..args.len().max(params.len()) {
        let (Some(a), Some(p)) = (slot(args, i), slot(params, i)) else {
            break;
        };
        pair(p, a, structs, flags);
    }
}

/// The type at position `i` of a list that may end in a rest element.
pub(crate) fn slot(ts: &[Type], i: usize) -> Option<&Type> {
    match (ts.get(i), ts.last()) {
        (Some(Type::Rest(e)), _) | (None, Some(Type::Rest(e))) => Some(e),
        (t, _) => t,
    }
}

/// Each field of `from` against the field of its name in `to`.
fn fields(
    (to, from): (&crate::check::StructFields, &crate::check::StructFields),
    structs: Option<&HashMap<String, Type>>,
    flags: &mut Flags,
) {
    for (k, f) in from.iter() {
        if let Some((_, t)) = to.iter().find(|(n, _)| n == k) {
            pair(t, f, structs, flags);
        }
    }
}

/// A pairing the walk does not peel: anything `from` mentions may stand
/// where anything `to` mentions is expected.
fn rest(to: &Type, from: &Type, flags: &mut Flags) {
    let any = mentions(from, &|t| matches!(t, Type::Any));
    let class = mentions(from, &|t| matches!(t, Type::ClassRef(_)) && names_class(t));
    let object = mentions(from, &|t| match t {
        Type::Struct(_) => true,
        Type::ClassRef(_) => !names_class(t),
        _ => false,
    });
    // a function taking a class instance (or a value of a placeholder,
    // which may be one), handed to the any lane, may be called with any
    // value there
    let takes_class = |t: &Type| matches!(t, Type::Function(ps, _) if ps.iter().any(|p| mentions(p, &|t| matches!(t, Type::ClassRef(_) | Type::TypeVar(_)))));
    flags.any_into_class |= any && mentions(to, &class_like)
        || mentions(to, &|t| matches!(t, Type::Any)) && mentions(from, &takes_class);
    flags.object_into_class |= object && mentions(to, &class_like);
    flags.into_object |= (any || class) && mentions(to, &object_like);
}

/// A class type, or a type parameter a specialization may make one.
fn class_like(t: &Type) -> bool {
    match t {
        Type::TypeVar(_) => true,
        Type::ClassRef(_) => names_class(t),
        _ => false,
    }
}

/// An object type (a placeholder naming no class among them), or a
/// type parameter a specialization may make one.
fn object_like(t: &Type) -> bool {
    match t {
        Type::Struct(_) | Type::TypeVar(_) => true,
        Type::ClassRef(_) => !names_class(t),
        _ => false,
    }
}

/// Whether `t` or a type inside it is one `hit` picks.
fn mentions(t: &Type, hit: &dyn Fn(&Type) -> bool) -> bool {
    hit(t)
        || match t {
            Type::Map(k, v) | Type::Dict(k, v) => mentions(k, hit) || mentions(v, hit),
            Type::MapIter(i) | Type::Rest(i) | Type::Array(i) => mentions(i, hit),
            Type::Nullable(i, _) | Type::Promise(i) => mentions(i, hit),
            Type::Function(ps, r) => ps.iter().any(|p| mentions(p, hit)) || mentions(r, hit),
            Type::Struct(fs) => fs.iter().any(|(_, t)| mentions(t, hit)),
            Type::Union(ts) => ts.iter().any(|t| mentions(t, hit)),
            _ => false,
        }
}
