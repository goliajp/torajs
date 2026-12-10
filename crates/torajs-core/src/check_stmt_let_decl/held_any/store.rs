//! Whether a store hands a slot a value whose kind nothing proved.
//!
//! `const xs: Map<string, number>[] = [w]` with `w: any` stores `w` as
//! it is (§13.2.4.1), and the annotation converts nothing (§14.3.1.2): a
//! slot laid out for Map pointers would read whatever `w` holds as one.
//! A value typed `any`, or an array literal with such an element, is
//! such a value; the slot then holds it as `any` at the layer the
//! evidence is at. A literal proves its own layer is an array, so only
//! the elements below it are held (`any[]`, `any[][]` when the literal
//! is nested); a value typed `any` holds the whole slot. The declared
//! type stays the slot's type for the TypeScript rules.
//!
//! The checker and the lowering ask the same question of their own
//! slot types ([`Slot`]), so the two agree on the layout.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU8, Ordering};

use super::family::{heap_family, heap_slot};
use crate::ast::{Ast, Expr, ExprId};
use crate::check::Type as T;
use crate::ssa::{ArrLayouts, Type};

/// How far a slot has to hold a stored value as it is: not at all, its
/// elements `n` arrays down, or the whole value. Ordered by how much of
/// the slot is held: `None < Elems(n) < Whole`, a smaller `n` holding
/// more.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Hold {
    None,
    Elems(u8),
    Whole,
}

impl Hold {
    /// The hold that keeps both `self` and `other` as they are.
    pub(crate) fn join(self, other: Hold) -> Hold {
        match (self, other) {
            (Hold::Whole, _) | (_, Hold::Whole) => Hold::Whole,
            (Hold::Elems(a), Hold::Elems(b)) => Hold::Elems(a.min(b)),
            (Hold::Elems(n), Hold::None) | (Hold::None, Hold::Elems(n)) => Hold::Elems(n),
            (Hold::None, Hold::None) => Hold::None,
        }
    }

    /// This hold of an element, seen from the array holding it.
    fn outer(self) -> Hold {
        match self {
            Hold::None => Hold::None,
            Hold::Whole => Hold::Elems(1),
            Hold::Elems(n) => Hold::Elems(n.saturating_add(1)),
        }
    }
}

/// A slot type as the checker or the lowering spells it.
pub(crate) trait Slot: Sized {
    /// The element slot of an array slot (an outer `| null` /
    /// `| undefined` aside).
    fn elem(&self) -> Option<Self>;
    /// Whether the slot reads its value at a layout of its own: an
    /// object type, a class, or one of the heap types.
    fn listed(&self) -> bool;
    fn promise(&self) -> bool;
}

impl Slot for &T {
    fn elem(&self) -> Option<Self> {
        match strip(self) {
            T::Array(el) => Some(el),
            _ => None,
        }
    }
    fn listed(&self) -> bool {
        let t = strip(self);
        heap_family(t) || matches!(t, T::Struct(_) | T::ClassRef(_))
    }
    fn promise(&self) -> bool {
        matches!(strip(self), T::Promise(_))
    }
}

fn strip(t: &T) -> &T {
    match t {
        T::Nullable(t, _) => t,
        t => t,
    }
}

/// A lowering slot type with the array layouts it is read against.
#[derive(Clone, Copy)]
pub(crate) struct SsaSlot<'a>(pub(crate) &'a Type, pub(crate) &'a ArrLayouts);

impl Slot for SsaSlot<'_> {
    fn elem(&self) -> Option<Self> {
        match self.0 {
            Type::Arr(id) => Some(SsaSlot(&self.1[id.0 as usize], self.1)),
            _ => None,
        }
    }
    fn listed(&self) -> bool {
        matches!(self.0, Type::Obj(_)) || heap_slot(self.0)
    }
    fn promise(&self) -> bool {
        *self.0 == Type::Promise
    }
}

/// A slot of every layout at once: whether the value is one whose kind
/// nothing proved at any layer, whatever slot it lands in.
#[derive(Clone, Copy)]
pub(crate) struct Open;

impl Slot for Open {
    fn elem(&self) -> Option<Self> {
        Some(Open)
    }
    fn listed(&self) -> bool {
        true
    }
    fn promise(&self) -> bool {
        false
    }
}

/// Whether `slot`, or an element slot some arrays down, reads its value
/// at a layout of its own.
pub(crate) fn held<S: Slot>(slot: &S) -> bool {
    slot.listed() || slot.elem().is_some_and(|e| held(&e))
}

/// How far `slot` has to hold `value` as it is. Either arm of a
/// conditional, the right operand of a comma and the operand of an
/// `as` are looked through for an array literal ([`arm_hold`]).
pub(crate) fn store_hold<S: Slot>(
    slot: &S,
    value: ExprId,
    ast: &Ast,
    types: &HashMap<ExprId, T>,
) -> Hold {
    if types.get(&value) == Some(&T::Any) {
        return if held(slot) { Hold::Whole } else { Hold::None };
    }
    match ast.get_expr(value) {
        Expr::Ternary {
            then_branch,
            else_branch,
            ..
        } => {
            let then = arm_hold(slot, *then_branch, ast, types);
            return then.join(arm_hold(slot, *else_branch, ast, types));
        }
        Expr::Sequence { right, .. } => return arm_hold(slot, *right, ast, types),
        Expr::As { expr, .. } => return arm_hold(slot, *expr, ast, types),
        _ => {}
    }
    let (Expr::Array(els), Some(el_slot)) = (ast.get_expr(value), slot.elem()) else {
        return Hold::None;
    };
    let any_arr = T::Array(Box::new(T::Any));
    let mut hold = Hold::None;
    for &el in els {
        let h = match ast.get_expr(el) {
            Expr::Spread { expr } => {
                let unknown = matches!(types.get(expr), Some(t) if *t == T::Any || *t == any_arr);
                if unknown && held(&el_slot) {
                    Hold::Whole
                } else {
                    Hold::None
                }
            }
            // an element that can only make a promise is one, whatever
            // the checker typed it
            _ if el_slot.promise() && super::super::any_promise_slot::makes_promise(el, ast) => {
                Hold::None
            }
            _ => store_hold(&el_slot, el, ast, types),
        };
        hold = hold.join(h.outer());
    }
    hold
}

/// [`store_hold`] of an operand the store hands on: an array literal it
/// yields holds the elements it has to, and an `any` operand of a value
/// typed otherwise is the business of the lanes that typed it so (an
/// `as` of an `any` value keeps its box where its type says so).
fn arm_hold<S: Slot>(slot: &S, e: ExprId, ast: &Ast, types: &HashMap<ExprId, T>) -> Hold {
    match store_hold(slot, e, ast, types) {
        Hold::Whole => Hold::None,
        h => h,
    }
}

/// The layer a binding or a return holds a store at: its own elements,
/// whatever layer the evidence is at. The TypeScript rules read a held binding's
/// elements at their declared type one layer down only
/// (`super::family::held_elem_decl`); a binding holding a nested layer
/// as `any[]` would refuse a callback over its rows
/// (`xs.forEach((row: Map<K, V>[]) => …)`) that tsc admits.
pub(crate) fn binding_layer(hold: Hold) -> Option<u8> {
    match hold {
        Hold::Elems(_) => Some(1),
        Hold::None | Hold::Whole => None,
    }
}

/// The annotation a return declared `slot` is spelled with to hold
/// what it returns (`hold`): `any` for the whole value, otherwise the
/// arrays kept with their `| null` / `| undefined` and the elements
/// `any`, at the layer [`binding_layer`] gives; `None` holds nothing.
pub(crate) fn hold_ann(slot: &T, hold: Hold) -> Option<String> {
    match hold {
        Hold::Whole => Some(crate::ast::type_ann::kw::any()),
        Hold::Elems(_) => binding_layer(hold)
            .map(|n| crate::check_type_to_ann::type_to_value_ann(&held_ty(slot, n))),
        Hold::None => None,
    }
}

/// The checker type of a slot typed `slot` that holds its elements `n`
/// arrays down: the arrays and each one's `| null` / `| undefined` kept,
/// the element under the `n`th one `any`.
pub(crate) fn held_ty(slot: &T, n: u8) -> T {
    match slot {
        _ if n == 0 => T::Any,
        T::Nullable(t, k) => T::Nullable(Box::new(held_ty(t, n)), *k),
        T::Array(el) => T::Array(Box::new(held_ty(el, n - 1))),
        _ => T::Any,
    }
}

/// The lowering mirror of [`held_ty`]: the array layouts interned for a
/// slot of type `slot` holding its elements `n` arrays down.
pub(crate) fn held_repr(slot: &Type, n: u8, layouts: &mut ArrLayouts) -> Type {
    match slot {
        _ if n == 0 => Type::Any,
        Type::Arr(id) => {
            let el = layouts[id.0 as usize];
            let inner = held_repr(&el, n - 1, layouts);
            Type::Arr(crate::ssa_lower::intern_arr_layout(layouts, inner))
        }
        _ => Type::Any,
    }
}

const SWITCH: &str = "TORAJS_STORE_HOLD";

/// The switch, read once per process: 0 not yet read, 1 closed, 2 open.
static ON: AtomicU8 = AtomicU8::new(0);

fn on() -> bool {
    match ON.load(Ordering::Relaxed) {
        0 => {
            let open = std::env::var(SWITCH).ok().as_deref() == Some("1");
            ON.store(if open { 2 } else { 1 }, Ordering::Relaxed);
            open
        }
        v => v == 2,
    }
}

/// `TORAJS_STORE_HOLD=1`: one stderr line for each store `site` holds
/// (`hold` not `None`), with the stored value, its source span and its
/// checker type, so a drop in the typed census can be read store by
/// store. Only the literal `1` opens the switch.
pub(crate) fn note(
    site: &str,
    (value, hold): (ExprId, Hold),
    ast: &Ast,
    types: &HashMap<ExprId, T>,
) {
    if hold == Hold::None || !on() {
        return;
    }
    let span = ast.expr_spans.get(value.0 as usize);
    let mut form = format!("{:?}", ast.get_expr(value));
    if let Some((cut, _)) = form.char_indices().nth(60) {
        form.truncate(cut);
    }
    let ty = types.get(&value);
    eprintln!(
        "torajs-store-hold: {site} {hold:?} expr={} span={span:?} ty={ty:?} {form}",
        value.0
    );
}
