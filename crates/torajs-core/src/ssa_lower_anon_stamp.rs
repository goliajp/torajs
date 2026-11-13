//! W-J Phase A1 follow-up — anon-stamp coverage for ObjectLit sids
//! interned during Pass 2 (e.g. inline `{x:1, y:2}` literals + generic
//! mono spawning fresh shapes per specialization).
//!
//! Pass 1.5 (`ssa_lower::lower_module`) builds an immutable snapshot
//! covering every sid visible at that boundary. Pass 2 lowerers that
//! encounter a fresh anonymous ObjectLit alloc previously stamped
//! `class_tag = 0` and fell out of every reflection consumer:
//!
//! - `__torajs_struct_layout_lookup(0) → NULL`
//!   → `__torajs_struct_field_count(NULL) → 0`
//!   → `struct_print.rs` Tag::Obj walker emits `{}` instead of bun's
//!   `{\n  x: 1,\n  y: 2,\n}` form.
//!
//! [`AnonStampPool`] swaps that fall-through for in-flight tag
//! assignment: every Pass 2 stamp call routes through
//! [`AnonStampPool::assign_or_get`] (`RefCell<AnonStampPool>` lives in
//! [`LowerCtx`]), missing sids land in `fresh_sids` + receive
//! contiguous tags. `lower_module` walks `fresh_sids` after Pass 2 to
//! append matching `ClassLayoutMeta` rows to `module.class_layouts` —
//! same shape the Pass 1.5 anonymous-ObjectLit loop emits per sid, so
//! the cycle visitor / reflection helpers see a uniform table.

use crate::ast::PropKey;
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};

use crate::ast::unit_marks::tags::UnitTags;
use crate::ssa;
use crate::ssa::Type;

mod fresh_layouts;
mod objlit_orders;
pub use fresh_layouts::append_fresh_class_layouts;
pub(crate) use objlit_orders::{MAX_COMBOS, spread_contribution};
mod orders_vary;

/// Pool of anonymous-ObjectLit sid → class_tag mappings. Initial
/// contents come from the Pass 1.5 snapshot; Pass 2 stamp sites push
/// fresh assignments in declaration order.
pub struct AnonStampPool {
    /// Pass 1.5 snapshot mappings (named tags `[1..=n_named]` excluded)
    /// + Pass 2 fresh insertions. Lookup-on-miss falls into
    ///   `assign_or_get` which allocates `next_tag` + records `fresh_sids`.
    sid_to_tag: HashMap<ssa::StructId, u32>,
    /// Sids that didn't appear in the snapshot — Pass 2 fresh stamps.
    /// `lower_module` walks this after Pass 2 to append matching
    /// `ClassLayoutMeta` rows to `module.class_layouts` so the runtime
    /// indexed view stays dense.
    fresh_sids: Vec<ssa::StructId>,
    /// Next tag to hand out. Starts at the snapshot's high-water mark
    /// (= `n_named + n_anon_snapshot + 1`) so fresh tags are disjoint
    /// from both named + snapshot anon tags + class_layouts is grown
    /// without renumbering.
    next_tag: u32,
    /// The highest tag the snapshot holds, a unit's range included.
    snapshot_end: u32,
    /// 404-01 / 405-03 — one row PER GENERIC MONO FACTORY:
    /// `(tag, layout sid, base class name)`, keyed for dedup by the
    /// factory's name. The alloc sid is the factory ObjectLit's
    /// STRUCTURAL intern, and two different generic classes with the
    /// same field shape share it (`G<number>` / `H<number>` both
    /// intern `{k: i64}`) — so a sid-keyed tag cannot carry class
    /// identity, the same lesson the named tags learned ("keyed by
    /// class name (not sid)"). Each factory therefore mints its OWN
    /// tag off the shared counter; the plain anon row of the sid
    /// stays untouched for plain object literals of that shape.
    generic_rows: Vec<(u32, ssa::StructId, String)>,
    /// Each factory's tag, and whether the factory itself has asked
    /// for it yet (a tag can be asked for before, [`Self::assign_generic`]).
    generic_by_factory: HashMap<String, (u32, bool)>,
    /// The class-tag lists the boxed adapters' fit tests read; a
    /// generic row of a listed class joins its list once Pass 2 has
    /// minted it (`ssa_lower_boxed_entry::admit_generic_rows`).
    kin_lists: Vec<ssa::StringId>,
    /// The object cast plans, whose class lists are widened the same
    /// way (`ssa_lower_checked_cast::plan`).
    cast_plans: Vec<ssa::StringId>,
    /// Sids a class factory stamped a CLASS tag onto. A factory's
    /// literal can intern to a sid other than the class's own (a
    /// field whose declared width differs from the literal's), and
    /// the runtime then treats that cell as a named instance — it
    /// buffers it as a cycle root — so the inline drop of that sid
    /// must take the class legs too, or it frees a buffered cell.
    class_minted: HashSet<ssa::StructId>,
    /// Cells of a layout whose properties were created in an order
    /// other than the layout's: a literal under a declared type is
    /// stored in the declared layout, but §10.1.11.1 enumerates in
    /// creation order, so such a cell wears its own tag whose rows
    /// list the slots in that order. Keyed by (layout, order), where
    /// `order[k]` is the layout index of the k-th created property.
    perm_tags: HashMap<(ssa::StructId, Vec<u32>), u32>,
    perm_rows: Vec<(u32, ssa::StructId, Vec<u32>)>,
    /// Creation orders other than the storage order, keyed by the
    /// storage layout's names in order (see [`Self::note_objlit_orders`]).
    objlit_orders: HashMap<Vec<PropKey>, Vec<Vec<PropKey>>>,
    orders_noted: bool,
    /// The layouts of the spread literals the run-time walk builds
    /// (`LowerCtx::open_spreads`), once asked for.
    pub(crate) open_spreads: Option<std::rc::Rc<HashSet<Vec<PropKey>>>>,
}

impl AnonStampPool {
    /// Build a pool wrapping the Pass 1.5 snapshot. `next_tag_start`
    /// is the first tag value handed out for a Pass 2 fresh sid —
    /// callers compute it as `n_named + sid_to_tag.len() + 1`.
    pub fn from_snapshot(snapshot: HashMap<ssa::StructId, u32>, next_tag_start: u32) -> Self {
        Self {
            sid_to_tag: snapshot,
            fresh_sids: Vec::new(),
            next_tag: next_tag_start,
            snapshot_end: next_tag_start - 1,
            generic_rows: Vec::new(),
            generic_by_factory: HashMap::new(),
            kin_lists: Vec::new(),
            cast_plans: Vec::new(),
            class_minted: HashSet::new(),
            perm_tags: HashMap::new(),
            perm_rows: Vec::new(),
            objlit_orders: HashMap::new(),
            orders_noted: false,
            open_spreads: None,
        }
    }

    /// The tag a cell of `sid` created in `order` wears: the plain anon
    /// tag for the layout's own order, otherwise one tag per order.
    pub fn assign_or_get_ordered(&mut self, sid: ssa::StructId, order: &[u32]) -> u32 {
        if order.iter().enumerate().all(|(i, &o)| i as u32 == o) {
            return self.assign_or_get(sid);
        }
        if let Some(&t) = self.perm_tags.get(&(sid, order.to_vec())) {
            return t;
        }
        let tag = self.next_tag;
        self.next_tag = self.next_tag.saturating_add(1);
        self.perm_tags.insert((sid, order.to_vec()), tag);
        self.perm_rows.push((tag, sid, order.to_vec()));
        tag
    }

    /// A class factory stamped a class tag onto a cell of `sid`.
    pub fn note_class_minted(&mut self, sid: ssa::StructId) {
        self.class_minted.insert(sid);
    }

    /// True when some class factory mints cells of `sid`.
    pub fn is_class_minted(&self, sid: ssa::StructId) -> bool {
        self.class_minted.contains(&sid)
    }

    /// 404-01 / 405-03 — the tag a generic mono factory's instances
    /// wear (see the field doc). One tag per factory, minted off the
    /// shared counter on first ask. `by_factory` is false when the ask
    /// comes before the factory is lowered (`ssa_lower_fn::this_guard`):
    /// `sid` is then the layout the factory answers, which gives way to
    /// the one it allocates when the factory itself asks.
    pub fn assign_generic(
        &mut self,
        (factory, by_factory): (&str, bool),
        sid: ssa::StructId,
        base: String,
    ) -> u32 {
        if let Some((t, asked)) = self.generic_by_factory.get_mut(factory) {
            if by_factory
                && !std::mem::replace(asked, true)
                && let Some(row) = self.generic_rows.iter_mut().find(|r| r.0 == *t)
            {
                row.1 = sid;
            }
            return *t;
        }
        let tag = self.next_tag;
        self.next_tag = self.next_tag.saturating_add(1);
        (self.generic_by_factory).insert(factory.to_string(), (tag, by_factory));
        self.generic_rows.push((tag, sid, base));
        tag
    }

    /// The recorded generic factory rows, for the merged fresh-row
    /// append.
    pub fn generic_rows(&self) -> &[(u32, ssa::StructId, String)] {
        &self.generic_rows
    }

    /// Record a class-tag list a fit test reads (see `kin_lists`).
    pub fn note_kin_list(&mut self, list: ssa::StringId) {
        self.kin_lists.push(list);
    }

    pub fn kin_lists(&self) -> &[ssa::StringId] {
        &self.kin_lists
    }

    /// Record an object cast plan (see `cast_plans`).
    pub fn note_cast_plan(&mut self, plan: ssa::StringId) {
        self.cast_plans.push(plan);
    }

    pub fn cast_plans(&self) -> &[ssa::StringId] {
        &self.cast_plans
    }

    /// Look up an existing tag for `sid` or allocate a fresh one. Fresh
    /// sids are recorded in `fresh_sids` so `lower_module` can append
    /// matching `ClassLayoutMeta` rows after Pass 2.
    pub fn assign_or_get(&mut self, sid: ssa::StructId) -> u32 {
        if let Some(&tag) = self.sid_to_tag.get(&sid) {
            return tag;
        }
        let tag = self.next_tag;
        self.next_tag = self.next_tag.saturating_add(1);
        self.sid_to_tag.insert(sid, tag);
        self.fresh_sids.push(sid);
        tag
    }

    /// The tag the snapshot gave `sid`.
    pub fn snapshot_tag(&self, sid: ssa::StructId) -> u32 {
        self.sid_to_tag[&sid]
    }

    pub fn snapshot_end(&self) -> u32 {
        self.snapshot_end
    }

    /// Read-only access to the sids that received Pass 2 fresh tags —
    /// `lower_module` walks this to emit matching `ClassLayoutMeta`
    /// rows + grow `module.class_layouts`.
    pub fn fresh_sids(&self) -> &[ssa::StructId] {
        &self.fresh_sids
    }

    /// Read-only iterator over `(sid, class_tag)` pairs. S126-5 —
    /// `lower_any_member_read` enumerates this alongside
    /// `class_name_to_tag` so anon-stamped class instances dispatch
    /// through the same monomorphic IC arm as named classes.
    pub fn sid_to_tag_iter(&self) -> impl Iterator<Item = (ssa::StructId, u32)> + '_ {
        self.sid_to_tag
            .iter()
            .map(|(&sid, &tag)| (sid, tag))
            .chain(self.perm_rows.iter().map(|(tag, sid, _)| (*sid, *tag)))
    }
}

/// Wrap the pool in a `RefCell` so the per-fn `LowerCtx` can borrow it
/// across multiple stamp sites without `&mut` lifetime grief.
pub type AnonStampPoolCell = RefCell<AnonStampPool>;

/// Build the Pass 1.5 snapshot pool from `class_name_to_tag` (named
/// classes hold tags up to `n_named`) + the current struct layouts.
/// Anonymous sids land in `[n_named+1..]` in sid order; under a unit's
/// tags a layout whose shape the unit lists takes the unit's tag
/// instead. Pass 2 fresh sids start after the highest.
pub fn build_snapshot_pool(
    (class_name_to_tag, n_named): (&HashMap<String, u32>, u32),
    aliases: &HashMap<String, Type>,
    (t, unit): (ssa::ShapeTables<'_>, Option<&UnitTags>),
) -> AnonStampPoolCell {
    let named_sids: HashSet<ssa::StructId> = class_name_to_tag
        .keys()
        .filter_map(|cname| match aliases.get(cname) {
            Some(Type::Obj(sid)) => Some(*sid),
            _ => None,
        })
        .collect();
    let mut next = n_named;
    let mut taken = HashSet::new();
    let snapshot: HashMap<ssa::StructId, u32> = (0..t.structs.len() as u32)
        .map(ssa::StructId)
        .filter(|sid| !named_sids.contains(sid))
        .map(|sid| {
            let own = unit.and_then(|u| u.anon.get(&ssa::shape_text(t, sid)));
            let tag = match own.copied().filter(|&tag| taken.insert(tag)) {
                Some(tag) => tag,
                None => {
                    next += 1;
                    next
                }
            };
            (sid, tag)
        })
        .collect();
    RefCell::new(AnonStampPool::from_snapshot(snapshot, next + 1))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn snapshot_hits_return_existing_tag() {
        let mut snap = HashMap::new();
        snap.insert(ssa::StructId(0), 1u32);
        snap.insert(ssa::StructId(1), 2u32);
        let mut pool = AnonStampPool::from_snapshot(snap, 3);
        assert_eq!(pool.assign_or_get(ssa::StructId(0)), 1);
        assert_eq!(pool.assign_or_get(ssa::StructId(1)), 2);
        assert!(pool.fresh_sids().is_empty());
    }

    #[test]
    fn fresh_sids_get_contiguous_tags_from_next_start() {
        let mut pool = AnonStampPool::from_snapshot(HashMap::new(), 5);
        assert_eq!(pool.assign_or_get(ssa::StructId(7)), 5);
        assert_eq!(pool.assign_or_get(ssa::StructId(8)), 6);
        assert_eq!(pool.assign_or_get(ssa::StructId(9)), 7);
        assert_eq!(pool.fresh_sids().len(), 3);
        // Re-querying a fresh sid returns the cached tag, no new alloc.
        assert_eq!(pool.assign_or_get(ssa::StructId(7)), 5);
        assert_eq!(pool.fresh_sids().len(), 3);
    }

    #[test]
    fn creation_orders_get_their_own_tags() {
        let mut pool = AnonStampPool::from_snapshot(HashMap::new(), 5);
        let plain = pool.assign_or_get(ssa::StructId(3));
        assert_eq!(pool.assign_or_get_ordered(ssa::StructId(3), &[0, 1]), plain);
        let swapped = pool.assign_or_get_ordered(ssa::StructId(3), &[1, 0]);
        assert_ne!(swapped, plain);
        assert_eq!(
            pool.assign_or_get_ordered(ssa::StructId(3), &[1, 0]),
            swapped
        );
        assert!(
            pool.sid_to_tag_iter()
                .any(|(sid, t)| sid == ssa::StructId(3) && t == swapped)
        );
    }

    #[test]
    fn foreign_orders_are_layout_indices() {
        let mut pool = AnonStampPool::from_snapshot(HashMap::new(), 1);
        let layout = vec![
            (PropKey::from("b"), Type::Str),
            (PropKey::from("x"), Type::I64),
        ];
        let bx = vec![PropKey::from("b"), PropKey::from("x")];
        let xb = vec![PropKey::from("x"), PropKey::from("b")];
        assert!(pool.foreign_orders(&layout).is_empty());
        // a literal stored in its own order records nothing
        assert!(!pool.add_order(bx.clone(), bx.clone()));
        assert!(!pool.add_order(xb.clone(), xb.clone()));
        assert!(pool.foreign_orders(&layout).is_empty());
        // only a literal stored in another layout's order does, and
        // only for that layout
        assert!(pool.add_order(bx.clone(), xb.clone()));
        assert_eq!(pool.foreign_orders(&layout), vec![vec![1, 0]]);
        let other = vec![
            (PropKey::from("x"), Type::I64),
            (PropKey::from("b"), Type::Str),
        ];
        assert!(pool.foreign_orders(&other).is_empty());
    }

    #[test]
    fn a_unit_shape_keeps_the_unit_tag() {
        let structs = vec![
            vec![(PropKey::from("x"), Type::I64)],
            vec![(PropKey::from("y"), Type::Str)],
        ];
        let arrs = ssa::ArrLayouts::default();
        let t = ssa::ShapeTables {
            structs: &structs,
            arrs: &arrs,
            sigs: &[],
        };
        let mut unit = UnitTags::default();
        unit.anon.insert(r#"{"y":Str}"#.to_string(), 2);
        // the unit's range is [1..=3]; no class is named
        let pool = build_snapshot_pool((&HashMap::new(), 3), &HashMap::new(), (t, Some(&unit)));
        let mut pool = pool.into_inner();
        assert_eq!(pool.snapshot_tag(ssa::StructId(1)), 2);
        assert_eq!(pool.snapshot_tag(ssa::StructId(0)), 4);
        assert_eq!(pool.snapshot_end(), 4);
        assert_eq!(pool.assign_or_get(ssa::StructId(2)), 5);
        // without the unit, the layouts follow the named range in order
        let pool = build_snapshot_pool((&HashMap::new(), 3), &HashMap::new(), (t, None));
        assert_eq!(pool.borrow().snapshot_tag(ssa::StructId(1)), 5);
    }

    #[test]
    fn snapshot_and_fresh_disjoint_tag_space() {
        let mut snap = HashMap::new();
        snap.insert(ssa::StructId(0), 1u32);
        let mut pool = AnonStampPool::from_snapshot(snap, 2);
        let t_fresh = pool.assign_or_get(ssa::StructId(5));
        assert_eq!(t_fresh, 2);
        assert_eq!(pool.assign_or_get(ssa::StructId(0)), 1);
    }
}
