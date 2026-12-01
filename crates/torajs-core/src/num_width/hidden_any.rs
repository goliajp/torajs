//! The bindings that may store a value the checker types by a
//! declaration while the lowering holds it as `any`.
//!
//! An escaped typed array lowers as an `Arr<Any>` (`escape.rs`), yet
//! the checker still reads `d[i]` by the declared element type; the
//! element parameter of a callback over such an array, or over an
//! `any[]`, takes the elements through the callback's all-`any` twin;
//! and an `any[]` read answers whatever the array holds. A binding
//! typed `number` that stores such a value converted it on the way in,
//! while §13.15.2 stores it as is: `t = t + d[1]` holds "0s" when the
//! element is "s". The check driver (`check_entry`) retypes these
//! bindings `any`; every other binding keeps its type.
//!
//! What an expression carries is in `hidden_any_sources`.
//!
//! Each declaration is its own node, so two same-named `let`s of one
//! function (sibling blocks, or an inner one shadowing an outer one)
//! are retyped apart; names resolve by block scope (`hidden_any_scope`).

use crate::ssa::id_hash::{HashMap, HashSet};

use super::captures::bodies;
use super::{Analysis, KeySet, Scope, SlotKeyId, SlotKeys};
use crate::ast::ExprId;
use crate::ast::type_ann::kw;
use crate::check::Type;

/// One point a value can sit in.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(super) enum Node {
    /// One declaration, by its index in `Graph::decls`.
    Decl(usize),
    /// A read through a slot key the scope walk could not pin to one
    /// declaration: a parameter, an element point, or every
    /// declaration of that key.
    Read(SlotKeyId),
    /// A write through such a key; it reaches every declaration of it.
    Write(SlotKeyId),
    /// An element read of an `any[]`, or a call answering through an
    /// any-widened clone typed `any` (`hidden_any_calls`).
    AnyVal,
    /// A direct call's argument.
    Arg(ExprId),
    /// What a function returns.
    Ret(String),
    /// A function that may return a value the program spells `any`
    /// (`returns`); it reaches only other returns.
    RetAny(String),
    /// What a container stores (`hidden_any_containers`).
    Into(SlotKeyId),
}

/// What a name resolves to: one node, or the slot keys of every
/// binding it may be.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Ref {
    At(Node),
    Keyed(Vec<SlotKeyId>),
}

impl Ref {
    pub(super) fn reads(&self) -> Vec<Node> {
        match self {
            Ref::At(n) => vec![n.clone()],
            Ref::Keyed(ks) => ks.iter().map(|k| Node::Read(*k)).collect(),
        }
    }

    pub(super) fn writes(&self) -> Vec<Node> {
        match self {
            Ref::At(n) => vec![n.clone()],
            Ref::Keyed(ks) => ks.iter().map(|k| Node::Write(*k)).collect(),
        }
    }

    /// This, and the `(fn, param)` names when it reads a parameter's key.
    pub(super) fn with_param(self, keys: &SlotKeys) -> (Ref, Option<(String, String)>) {
        let param = match &self {
            Ref::At(Node::Read(k)) => keys.param_names(*k),
            _ => None,
        };
        (self, param)
    }
}

pub(super) struct Decl {
    pub(super) key: SlotKeyId,
    /// The initializer of a retype candidate ([`candidate`]).
    pub(super) init: Option<ExprId>,
    /// Where the values it holds come from (`returns`).
    pub(super) origin: Origin,
}

/// What a declaration says about the values it holds.
#[derive(Clone, Copy, Debug)]
pub(super) enum Origin {
    /// A `const` with no annotation: its initializer is all it holds.
    Fixed(ExprId),
    /// A `let` / `var`, a binding with an annotation (which a desugar
    /// pass may have written) or a loop binding: its initializer, or the
    /// element it reads, and every value stored to its name.
    Open(ExprId),
    /// A parameter, and whether its annotation leaves its kind open
    /// (absent, or `any`).
    Param(bool),
    /// A binding the walk does not trace (`using`, a catch binding, a
    /// loop binding with no element read).
    Unknown,
}

/// Lifted fn and captured name → the binding its creator handed it.
/// `None` marks two creators that disagree.
pub(super) type CapMap = HashMap<(String, String), Option<Ref>>;

pub(super) struct Graph<'s> {
    pub(super) any_escaped: &'s KeySet,
    /// [`escaped_values::of`].
    pub(super) escaped_values: &'s KeySet,
    pub(super) keys: &'s SlotKeys,
    pub(super) edges: HashMap<Node, Vec<Node>>,
    pub(super) seeds: Vec<Node>,
    pub(super) decls: Vec<Decl>,
    /// The captures resolved by the previous pass, and by this one.
    pub(super) caps_in: CapMap,
    pub(super) caps_out: CapMap,
    /// [`Decl::origin`] by declaration as the previous pass found them:
    /// a capture names a declaration of a body walked later.
    pub(super) origins_in: Vec<Origin>,
    /// What the return walk looks up, built when a return first asks
    /// and shared by every pass.
    pub(super) lookups: &'s std::cell::OnceCell<returns::Lookups>,
    /// [`super::hidden_any_calls::AnyParams`], built when a call first
    /// asks and shared by every pass.
    pub(super) any_params: &'s std::cell::OnceCell<super::hidden_any_calls::AnyParams>,
    /// The kinds the returns of each function with no scalar return
    /// annotation hide behind `any` (`returns::kinds`).
    pub(super) ret_kinds: std::cell::RefCell<returns::RetKinds>,
    /// The block frames of the body being walked, outermost first:
    /// its parameters, then its own top-level bindings.
    pub(super) frames: Vec<HashMap<String, Node>>,
    /// Each object literal field value, with the field point it sets.
    pub(super) lit_fields: Vec<(Node, ExprId)>,
    /// The bindings a closure's twin would store an `any` parameter
    /// into (`fn_stores`).
    pub(super) fn_stores: Vec<Node>,
}

/// What the check driver changes for the next round: the initializers
/// of the declarations to retype `any`, the call arguments that may
/// carry a value of another kind than the checker reads them as, the
/// object literal field values whose field may be stored one, and the
/// functions that may return one. `filled` are the containers such a
/// value is stored into, which the width analysis itself turns into
/// escapes, and `escaped_values` the promise value points that settle
/// with one ([`escaped_values::of`]).
#[derive(Default)]
pub(crate) struct HiddenAny {
    pub(crate) inits: HashSet<ExprId>,
    pub(crate) args: HashSet<ExprId>,
    pub(crate) fields: HashSet<ExprId>,
    pub(crate) rets: HashSet<String>,
    pub(super) filled: Vec<SlotKeyId>,
    pub(super) escaped_values: KeySet,
}

/// The initializers of the declarations to retype `any`, and the call
/// arguments that may carry such a value. `elem_params` are the
/// parameters handed values of any kind: callback parameters handed
/// `any` elements (`hof_receivers::settle`) and the widened parameters
/// of the any-widened clones (`hidden_any_seeds`).
pub(super) fn collect(
    a: &Analysis<'_>,
    any_escaped: &KeySet,
    elem_params: &HashSet<(String, String)>,
) -> HiddenAny {
    let bodies = bodies(a.ast);
    // one pass per closure nesting level settles the captures
    let mut caps = CapMap::default();
    let mut origins = Vec::new();
    let lookups = std::cell::OnceCell::new();
    let any_params = std::cell::OnceCell::new();
    let escaped_values = escaped_values::of(a, any_escaped);
    let g = loop {
        let mut g = Graph {
            any_escaped,
            keys: &a.keys,
            edges: HashMap::default(),
            escaped_values: &escaped_values,
            seeds: (elem_params.iter())
                .map(|(f, p)| Node::Read(a.keys.param(f, p)))
                .collect(),
            decls: Vec::new(),
            caps_in: caps,
            caps_out: CapMap::default(),
            origins_in: origins,
            lookups: &lookups,
            any_params: &any_params,
            frames: Vec::new(),
            lit_fields: Vec::new(),
            fn_stores: Vec::new(),
            ret_kinds: Default::default(),
        };
        for b in &bodies {
            g.walk_body(a, b);
        }
        if g.caps_out == g.caps_in {
            break g;
        }
        caps = g.caps_out;
        origins = g.decls.iter().map(|d| d.origin).collect();
    };
    g.retyped()
}

/// A `let` / `const` declared `number`, `string`, `boolean` or with
/// no annotation, whose initializer the checker types as one of those
/// three, is a retype candidate.
pub(super) fn candidate(a: &Analysis<'_>, type_ann: Option<&str>, init: ExprId) -> bool {
    matches!(type_ann, None | Some(kw::NUMBER | kw::STRING | kw::BOOLEAN))
        && matches!(
            a.expr_types.get(&init),
            Some(Type::Number | Type::String | Type::Boolean)
        )
}

impl Graph<'_> {
    /// Edges from every source `value` carries into each of `dsts`.
    pub(super) fn flow(&mut self, a: &Analysis<'_>, dsts: &[Node], value: ExprId, scope: &Scope) {
        if dsts.is_empty() {
            return;
        }
        let mut srcs = Vec::new();
        self.sources(a, value, scope, &mut srcs);
        for s in srcs {
            self.edges
                .entry(s)
                .or_default()
                .extend(dsts.iter().cloned());
        }
    }
}

mod escaped_values;
mod fn_stores;
mod resolve;
mod returns;
mod retyped;

#[cfg(test)]
#[path = "hidden_any_tests.rs"]
mod tests;
