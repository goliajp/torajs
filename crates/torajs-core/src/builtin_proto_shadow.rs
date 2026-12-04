//! Which builtin-prototype methods this module might monkey-patch —
//! the whole-program fact that lets the typed tier stay straight-line.
//!
//! RFC 20260806-typed-tier-proto-shadow. The measured problem: a typed
//! receiver never reaches the anyvalue method dispatcher, so the patch
//! bitmap and the delete tombstones the dispatcher consults are invisible
//! to it. 96 of 96 probes across `number[]` / `string[]` / `string` /
//! `number` receivers missed a patch that every `any`-typed receiver saw.
//!
//! The fix is not a runtime guard at each site — torajs is AOT with no
//! deopt tier, and 96 diamonds is unconditional artifact cost paid by
//! every program to serve one almost no program performs. It is a
//! compile-time stand-down: the typed lowering arms decline for the
//! `(family, method)` pairs this module says are reachable, and the
//! call is typed `any` instead, which routes it through the arm that
//! already exists for a concrete receiver whose member read answers Any
//! (`ssa_lower_any_method_call`'s cluster-#4 branch) — receiver boxing,
//! argv and the ownership account are all that arm's, already built.
//! Nothing new is emitted. The runtime bitmap decides, which keeps the
//! ordering exact — a call sequenced *before* the patch still answers
//! from the kernel, because the bitmap is read when the call runs, not
//! when it is compiled.
//!
//! # Soundness
//!
//! A builtin prototype is only mutable by a program that can first name
//! it, and it can only be named through a member access spelled
//! `prototype`, or through `getPrototypeOf`. A program containing
//! neither holds no builtin prototype at all, so its typed tier is
//! unconditionally safe — that is the zero-cost common
//! case, and it is why `bench/`'s 87 files (none of which mention any of
//! those spellings) compile to the same bytes as before.
//!
//! Each syntactic occurrence of `X.prototype` is its own `ExprId` with
//! exactly one parent, so "is this occurrence used as a member base"
//! decides escape exactly: if some `Member`/`Index` names it as the
//! object, that access *is* its parent and nothing else can see it; if
//! none does, its parent is something else — a binding, an argument, a
//! return — and the prototype has escaped where we can no longer track
//! writes to it, so its family stands down wholesale.
//!
//! # Known residue (pre-existing, not introduced here)
//!
//! `__proto__` is deliberately not a trigger. The desugar passes emit
//! their own `__proto__` member reads to wire the injected builtin
//! classes' prototype chains (`ast/class_globals_register.rs`), and
//! nothing in the node shape tells those apart from a user's — treating
//! it as one stood every program's typed tier down globally, which is
//! how this was found. So `o.__proto__.join = f` keeps today's
//! behaviour, the same as the aliasing case below.
//!
//! A builtin reached under another name — `const A = Array; A.prototype
//! .join = f`, or `[].constructor` through a dynamic key — is not
//! detected, because tracking it is escape analysis and treating every
//! unknown identifier's prototype as a builtin's would stand the typed
//! tier down for every program that defines a class. Such a program
//! keeps today's behaviour on typed receivers. This narrows an existing
//! hole rather than opening one: before this pass, *every* typed
//! receiver missed *every* patch.

use crate::ssa::id_hash::HashSet;

/// The module walk that fills a [`ShadowSet`]. A child module so it
/// writes this one's private fields unchanged.
mod exec_writes;
mod hooks;
mod promise_pinned;
mod scan;
mod then_closed;
pub(crate) mod typed_exec;

pub(crate) use hooks::{arr_to_string_shadowed, writes_global_object_property, written_globals};
pub(crate) use scan::collect_shadowed_builtin_methods;
pub(crate) use then_closed::then_opening;

/// Constructors whose `.prototype` carries methods the typed tier
/// lowers directly. An identifier outside this list is a user class or
/// an alias; a write to its prototype cannot shadow a builtin method,
/// and an alias that hides a builtin is the residue documented above.
const BUILTIN_CTORS: &[&str] = &[
    "Array", "String", "Number", "Boolean", "Date", "RegExp", "Map", "Set", "WeakMap", "WeakSet",
    "Promise", "Function", "Object", "BigInt", "Symbol",
];

/// The builtin families a receiver can belong to, spelled exactly as the
/// constructor is — the scan keys on the source name and the gate maps a
/// receiver type onto the same spelling, so the two cannot drift apart.
pub(crate) type Family = &'static str;

/// What a module may shadow, at the coarsest granularity that is still
/// honest about what was proven.
#[derive(Default)]
pub(crate) struct ShadowSet {
    /// Something unattributable happened — every family stands down.
    all: bool,
    /// Families whose method set could not be pinned down (a computed
    /// key, or a prototype value that escaped this pass's reach).
    families: HashSet<Family>,
    /// The precise pairs: `Array.prototype.join = f` names exactly one.
    methods: HashSet<(Family, String)>,
    /// The well-known symbols this module installs a handler for,
    /// spelled as the property name after `Symbol.` — "iterator",
    /// "hasInstance", and so on.
    ///
    /// Separate from the pairs above because a symbol hook is not
    /// reached the way a method is. `arr[Symbol.iterator] = f` writes
    /// an OWN property on one array, which no prototype-shaped
    /// question sees, and the typed lanes fold the operation the hook
    /// is supposed to intercept — the spread lanes read the backing
    /// store rather than going through §7.4.2 GetIterator, the
    /// `instanceof` ladder compares class tags rather than calling
    /// §13.10.2's handler. So `[...arr]` and `x instanceof C`
    /// answered one thing while the same values spelled `any`
    /// answered another.
    ///
    /// Whole-program and unquantified for the same reason the pairs
    /// are: which object a hook landed on is not a question a
    /// syntactic scan can answer. A program that never spells
    /// `Symbol.<x>` in a write position pays nothing.
    symbol_hooks: HashSet<String>,
    /// A write under a computed key the scan could not read back to a
    /// `Symbol.<x>` spelling — every hook question answers yes.
    symbol_hook_opaque: bool,
    /// Namespace STATICS this module writes: `Object.keys = f`,
    /// `Math.max = f`, `JSON.stringify = f`. A different object from
    /// the prototypes above — `Object.keys` is a property of the
    /// constructor, not of `Object.prototype` — and a different set of
    /// blind lowering arms: the typed tier claims these calls off the
    /// callee's syntax and never reads the object at all.
    statics: HashSet<(String, String)>,
    /// Namespaces whose static set could not be pinned down (a
    /// computed key, a `defineProperty` with a non-literal key).
    statics_opaque: HashSet<String>,
    /// Global-object properties this module writes by name, whether
    /// through `globalThis` or by assigning the bare name. The bare
    /// global FUNCTIONS (`parseInt`, `isNaN`, the URI four) are folded
    /// both as a call and as a value, off an interned cell that the
    /// global object's own bag never reaches.
    globals: HashSet<String>,
    /// A write, delete or definition that may name `exec` on any
    /// object: an own `exec` on a RegExp is what §22.2.7.1 RegExpExec
    /// calls in place of the builtin matcher. A `__proto__` write
    /// counts too: it can give a RegExp a prototype other than
    /// %RegExp.prototype%.
    exec_written: bool,
    /// The `then` closure proof's run-to-run state (`then_closed`).
    then: then_closed::ThenClosure,
    /// [`Self::promise_statics_pinned`], once asked.
    promise_pinned: std::cell::OnceCell<bool>,
}

impl ShadowSet {
    /// True when the program provably cannot reach any builtin
    /// prototype — the case the typed tier is free in.
    pub(crate) fn is_empty(&self) -> bool {
        !self.all
            && self.families.is_empty()
            && self.methods.is_empty()
            && self.symbol_hooks.is_empty()
            && !self.symbol_hook_opaque
            && self.statics.is_empty()
            && self.statics_opaque.is_empty()
            && self.globals.is_empty()
            && !self.exec_written
    }

    /// Might a value in this module carry a handler for the well-known
    /// symbol `name`? See [`Self::symbol_hooks`].
    pub(crate) fn hook_written(&self, name: &str) -> bool {
        self.symbol_hook_opaque || self.symbol_hooks.contains(name)
    }

    /// Might a value in this module carry an iteration hook the typed
    /// spread lanes cannot see?
    pub(crate) fn iterator_hook_written(&self) -> bool {
        self.hook_written("iterator")
    }

    /// Might iterating a `family` value in this module have to go
    /// through §7.4.2 GetIterator rather than the backing store? Two
    /// ways to lose the shortcut: the family's own
    /// `[Symbol.iterator]` replaced on its prototype (which is
    /// `values` for Array, §23.1.3.36), or an own hook installed on
    /// some instance.
    pub(crate) fn shadows_iteration(&self, family: Family) -> bool {
        self.iterator_hook_written() || self.shadows(family, "values")
    }

    /// Might a write or delete in this module reach the own property
    /// `key` of %Function.prototype%?
    pub(crate) fn reaches_function_proto(&self, key: &str) -> bool {
        self.all
            || self.families.contains("Function")
            || self.methods.contains(&("Function", key.to_string()))
    }

    /// Might an element read or write on an array land on a property
    /// this module put on `Array.prototype` or `Object.prototype` (a
    /// hole reads through the chain), or on a prototype it swapped in?
    /// Any write to either prototype counts: which keys a computed or
    /// defined write names is not something to bet a read on.
    pub(crate) fn may_reach_element_accessor(&self) -> bool {
        self.all
            || self.exec_written
            || self.families.contains("Array")
            || self.families.contains("Object")
            || self
                .methods
                .iter()
                .any(|(f, _)| *f == "Array" || *f == "Object")
    }

    /// Does this module write `<ns>.<name>`? See [`Self::statics`].
    pub(crate) fn writes_static(&self, ns: &str, name: &str) -> bool {
        self.statics_opaque.contains(ns)
            || self.statics.contains(&(ns.to_string(), name.to_string()))
    }

    /// Does this module write the global-object property `name`, AND
    /// is `name` one whose fold can stand down? See [`Self::globals`]
    /// and `globals_table::is_standdown_global_fn` — the rest of
    /// the builtin globals keep their loud refusal, so admitting them
    /// here would route reads to an object nothing had written.
    pub(crate) fn writes_global(&self, name: &str) -> bool {
        crate::globals_table::is_standdown_global_fn(name) && self.globals.contains(name)
    }

    /// Might a RegExp in this module answer a protocol method (@@match,
    /// @@replace, …) other than the native kernels do? A write to
    /// %RegExp.prototype% or to some object's `exec`, or a protocol
    /// symbol hook — the facts behind the runtime's touched bit and
    /// own-property test, which a typed call never consults.
    pub(crate) fn regexp_protocol_touched(&self) -> bool {
        self.all
            || self.exec_written
            || self.families.contains("RegExp")
            || self.methods.iter().any(|(f, _)| *f == "RegExp")
            || ["match", "matchAll", "replace", "search", "split", "species"]
                .iter()
                .any(|h| self.hook_written(h))
    }

    /// Should a typed `s.<method>(re, …)` with a RegExp-typed first
    /// argument stand down to the dispatcher, whose String arm runs
    /// step 2's `@@<method>` lookup and the protocol seam?
    pub(crate) fn shadows_regexp_arg(&self, family: Family, method: &str) -> bool {
        family == "String"
            && matches!(
                method,
                "match" | "matchAll" | "replace" | "replaceAll" | "search" | "split"
            )
            && self.regexp_protocol_touched()
    }

    pub(super) fn set_exec_written(&mut self) {
        self.exec_written = true;
    }

    pub(super) fn add_global_write(&mut self, name: &str) {
        self.globals.insert(name.to_string());
    }

    pub(super) fn add_static_write(&mut self, ns: &str, name: &str) {
        self.statics.insert((ns.to_string(), name.to_string()));
    }

    pub(super) fn add_static_opaque(&mut self, ns: &str) {
        self.statics_opaque.insert(ns.to_string());
    }

    pub(super) fn add_symbol_hook(&mut self, name: &str) {
        self.symbol_hooks.insert(name.to_string());
    }

    pub(super) fn set_symbol_hook_opaque(&mut self) {
        self.symbol_hook_opaque = true;
    }

    /// Families the fallback lane is known to serve — an allowlist, not
    /// a denylist, because two sweeps showed the gaps are wherever we
    /// have not looked rather than in one identifiable place.
    ///
    /// Opening every family at once moved 40 test262 cases from `pass`
    /// to `incompatible:not yet supported`; excluding the
    /// `Array.prototype` higher-order methods moved a different 19
    /// (`Promise.allSettled` / `Promise.any` / the async iterator
    /// prototypes). Chasing that family by family is one ~10-minute
    /// sweep per round with no reason to expect the next round to be
    /// the last. So the rule is inverted: stand down only where a probe
    /// has actually shown the dispatcher answering, which is exactly
    /// the families `bypass_probe.py` covers. A patch on anything else
    /// keeps today's behaviour — wrong, but no worse than before, and
    /// never at the cost of a program's build.
    ///
    /// Widening this list is not a one-line change. The order is fixed
    /// and was learned the expensive way: teach the fallback lane to
    /// serve the family, prove it with a probe, and only then let the
    /// gate open. Opening first is what produced both regressions
    /// above. Promise was added once the closure-cell wrap and the
    /// argument-typing fix had removed both reasons the lane could not
    /// serve a stood-down call — a sweep then showed its 19 regressions
    /// gone.
    /// Each family joined only once its probe read BYPASS on the typed
    /// receiver *and* `ok` on the `<any>` control — the control is what
    /// pins the miss on the typed tier rather than on the dispatcher,
    /// and `tr-err` of 0 is what says the probe ran at all (a wrapper
    /// that cannot execute measures nothing, which is how Promise's
    /// first reading came back empty).
    ///
    /// **BigInt is deliberately absent.** Its typed rows bypass, but so
    /// do its `<any>` rows: the dispatcher does not consult the bitmap
    /// for a bigint receiver either, so standing the typed tier down
    /// would hand those calls to a lane that answers no better. The
    /// gap is real and still open — it is just not this gate's to fix,
    /// and opening here would claim a fix the probe does not show.
    const MEASURED_FAMILIES: &[Family] = &[
        "Array", "String", "Number", "Promise", "Map", "Set", "Date", "RegExp", "Boolean",
        "Symbol", "WeakMap", "WeakSet",
    ];

    /// Should the typed tier stand down for this call?
    ///
    /// `Object` counts for every receiver: every builtin prototype ends
    /// its own [[Prototype]] chain at `Object.prototype`, so a patch
    /// there is reachable from an array, a string and a number alike.
    ///
    /// A RegExp's `test` and `exec` also stand down under
    /// [`Self::exec_written`]: §22.2.6.16 test calls the receiver's
    /// `exec` through §22.2.7.1 RegExpExec, and `re.exec(s)` is a
    /// property read the kernel call skips.
    pub(crate) fn shadows(&self, family: Family, method: &str) -> bool {
        (Self::MEASURED_FAMILIES.contains(&family) && self.reaches(family, method))
            || (family == "RegExp" && matches!(method, "test" | "exec") && self.exec_written)
    }

    /// Does a write this module performs reach `family`'s `method`?
    fn reaches(&self, family: Family, method: &str) -> bool {
        self.all
            || self.families.contains(family)
            || self.families.contains("Object")
            || self.methods.contains(&(family, method.to_string()))
            || self.methods.contains(&("Object", method.to_string()))
    }

    /// The builtin methods that take a function argument. Only these
    /// can push a fn-name argument into an any-boxed argv slot when
    /// the call stands down, so only these earn the wrap.
    ///
    /// The restriction is not tidiness — it is correctness. Wrapping
    /// rewrites a function name into a `__forward_*` cell, which
    /// changes the value's *identity*, and `Object.getPrototypeOf`
    /// sets [`Self::all`], so an unrestricted question answers yes at
    /// every member call in any program that calls it. That wrapped
    /// `Object.getPrototypeOf(asyncGenFn)` and made
    /// %AsyncGeneratorFunction% answer as %GeneratorFunction% — two
    /// gate fixtures, caught the first time this axis ran.
    const CALLBACK_TAKING: &[&str] = &[
        "map",
        "filter",
        "reduce",
        "reduceRight",
        "forEach",
        "some",
        "every",
        "flatMap",
        "find",
        "findIndex",
        "findLast",
        "findLastIndex",
        "sort",
    ];

    /// Might a call to `method` stand down *and* carry a callback?
    ///
    /// The pre-typecheck fn-to-closure wrap
    /// ([`crate::ast_collect_fn_closure`]) needs this before any
    /// receiver has a type, so it asks the question unquantified by
    /// family: a yes on any measured family is a yes for every
    /// receiver at that method name. Over-answering costs one closure
    /// wrap in a program that already patches a builtin prototype;
    /// under-answering costs that program its build.
    pub(crate) fn may_stand_down(&self, method: &str) -> bool {
        Self::CALLBACK_TAKING.contains(&method)
            && Self::MEASURED_FAMILIES
                .iter()
                .any(|&f| self.reaches(f, method))
    }

    fn widen(&mut self, family: Family) {
        self.families.insert(family);
    }
}

/// The receiver's builtin family, for the gate. `None` = a receiver
/// whose methods the typed tier owns outright (a struct, a closure) or
/// one already on the any-lane, where the dispatcher runs anyway.
/// Keyed on the checker's type rather than the SSA one so the gate can
/// answer before the receiver is lowered — the decision is whether to
/// enter the lowering arms at all.
///
/// `Any` answers `None` on purpose: such a receiver already reaches the
/// dispatcher, which does its own consult.
pub(crate) fn family_of(ty: &crate::check::Type) -> Option<Family> {
    use crate::check::Type;
    Some(match ty {
        Type::Array(_) => "Array",
        Type::String => "String",
        Type::Number => "Number",
        Type::Boolean => "Boolean",
        Type::Date => "Date",
        Type::RegExp => "RegExp",
        Type::Map(..) => "Map",
        Type::Set => "Set",
        Type::WeakMap => "WeakMap",
        Type::WeakSet => "WeakSet",
        Type::Promise(_) => "Promise",
        Type::BigInt => "BigInt",
        Type::Symbol => "Symbol",
        _ => return None,
    })
}
