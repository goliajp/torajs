//! The property and return slots some store hands a function value of
//! another face than the slot's declared type: `{ f: mk2(1) }` into a
//! `{ f: (y?: number) => number }` binding, `this.f = mk2(1)`, or
//! `return mk2(1)` from a function declared to return that type, where
//! `mk2` returns `(y?: number) => any`.
//!
//! A call through such a slot is shaped by the slot's face while the
//! value was compiled in its own, so the body read a boxed return as an
//! f64 (`o.f()` printed NaN, bun 6). The checker records the slot here
//! (`check::face_slots`); a call through it rides the boxed entry, whose
//! adapter unboxes per the stored value's own face, and the checker
//! types it by what the stored values return
//! (`check_type_of_call::fn_slot_ret`). Only a slot some store recorded
//! changes its calls; every other field, element and return keeps its
//! direct call.

use std::collections::{HashMap, HashSet};

use super::ExprId;

#[derive(PartialEq, Debug, Clone, Default)]
pub struct FaceSlots {
    /// (owner, field): the owner is the class that declares the field,
    /// or the structural spelling (`check::type_to_ann`) of an inline
    /// struct type, so literals of one shape share the verdict.
    pub fields: HashSet<(String, String)>,
    /// The functions that return such a value.
    pub rets: HashSet<String>,
    /// The element slots: the spelling (`check::type_to_ann`) of an
    /// array's function element type some store (an element write, an
    /// array literal's element, `push` / `unshift` / `splice`) handed
    /// such a value. Every array of that element type shares the
    /// verdict, as an array value moves between bindings of its type.
    pub elems: HashSet<String>,
    /// Pairs of element-slot keys one array value is read and written
    /// under (`const b: G[] = a` with `a: F[]`): a key entering
    /// [`Self::elems`] brings every key aliased to it.
    pub elem_aliases: HashSet<(String, String)>,
    /// The calls through such a slot, a binding of the let-lane census
    /// or an `argv_boxed_params` parameter the checker typed `any`:
    /// their boxed answer is returned unconverted. Filled after
    /// checking.
    pub ret_any: HashSet<ExprId>,
    /// The calls that hand a function argument of another face to a
    /// stored function value with no declaration in sight: each rides
    /// the callee's boxed entry. Filled while checking.
    pub boxed_calls: HashSet<ExprId>,
    /// The object literals whose member stores the census was handed,
    /// each with the slot types it was handed them for: a literal
    /// missing here, or here only for another slot type, stores its
    /// members unrecorded.
    pub objlits: HashMap<ExprId, Vec<crate::check::Type>>,
    /// The initializers of immutable `const n = f` bindings, each with
    /// the declared function `f` reads where the binding is declared.
    /// Filled afresh by every run of the checker.
    pub const_fn_inits: HashMap<ExprId, ConstFnInit>,
    /// The names of the bindings whose initializers are in
    /// `const_fn_inits`: a call naming none of them finds no record, so
    /// it skips the walk for a top-level binding of that name.
    pub const_fn_names: HashSet<String>,
    /// The `.then` / `.catch` handler arguments over a `Promise<any>`
    /// that name a top-level function whose parameter lane a settled
    /// value can fail to fit, each with that function: its any twin
    /// runs on such a value. Filled afresh by every run of the checker.
    pub then_bare: HashMap<ExprId, String>,
    /// The `.then` / `.catch` handler arguments naming a local binding
    /// that shares its name with a top-level function. Filled afresh by
    /// every run of the checker.
    pub then_local: HashSet<ExprId>,
    /// The identifier reads of a function-typed name: one no local
    /// binding answered, with the name (a top-level declaration, or a
    /// top-level binding), and one of a local immutable `const h = f`,
    /// with the declaration it holds. Filled afresh by every run of the
    /// checker.
    pub fn_reads: HashMap<ExprId, String>,
}

/// The declared function an immutable `const n = f` binding holds, as
/// the checker resolved `f` where the binding is declared.
#[derive(PartialEq, Debug, Clone)]
pub struct ConstFnInit {
    /// The top-level `function` the binding holds.
    pub decl: String,
    /// `f` reads that declaration itself, not another such binding.
    pub direct: bool,
}

impl FaceSlots {
    /// Does field `name` of a receiver owned by `owner` hold such a
    /// value? A class field is recorded under its declaring class, so a
    /// class receiver asks each of its ancestors too.
    pub fn field_hit(
        &self,
        class_parents: &HashMap<String, Option<String>>,
        owner: &str,
        name: &str,
    ) -> bool {
        if self.fields.is_empty() {
            return false;
        }
        let mut cur = Some(owner);
        while let Some(o) = cur {
            if self.fields.contains(&(o.to_string(), name.to_string())) {
                return true;
            }
            cur = class_parents.get(o).and_then(|p| p.as_deref());
        }
        false
    }
}
