//! Which receivers of a class type may hold an object laid out
//! otherwise than the class.
//!
//! The checker notes every object admitted into a class type it is not
//! an instance of (`Ast::class_crossings`): an instance of another
//! class, which lays out its own fields, and an object of no class
//! (`class_crossing::behind_object`). A field of the class sits where
//! the receiver's own layout puts it only when every such object puts
//! it there too; any other field is read and written by name through
//! the any lane, as a generic instance view's is, and every field of a
//! class some object of unknown layout may stand behind is. A body's
//! own `this` is an instance of its class or below: every call a
//! crossing reaches runs the instance's own body.
//!
//! The answers live on [`Cross`], which reads a named type's layout
//! as pass 0.5 resolved it: the may-throw analysis asks the lowering's
//! own questions before any fn is lowered, so a read it judges not to
//! go by name is one the lowering reads at its offset.

use std::cell::OnceCell;
use std::collections::{HashMap, HashSet};

use crate::ast::{Ast, Expr, ExprId, PropKey};
use crate::ssa::Type;
use crate::ssa_lower::LowerCtx;

mod open;
pub(crate) mod shapes;

/// What the crossing questions read: the program, its checked types,
/// the layouts interned so far, and the spread literals the run-time
/// walk builds, found once on first need.
pub(crate) struct Cross<'a> {
    pub(crate) ast: &'a Ast,
    pub(crate) expr_types: &'a HashMap<ExprId, crate::check::Type>,
    pub(crate) aliases: &'a HashMap<String, Type>,
    pub(crate) struct_layouts: &'a [Vec<(PropKey, Type)>],
    pub(crate) open: &'a OnceCell<HashSet<Vec<PropKey>>>,
}

impl LowerCtx<'_> {
    /// The crossing questions over the layouts interned so far.
    #[inline]
    pub(crate) fn cross(&self) -> Cross<'_> {
        Cross {
            ast: self.ast,
            expr_types: self.expr_types,
            aliases: self.aliases,
            struct_layouts: &self.struct_layouts[..],
            open: &self.proofs.facts.open_spreads,
        }
    }

    /// [`Cross::crossed_type`].
    #[inline]
    pub(super) fn crossed_type(&self, ty: Option<&crate::check::Type>, name: Option<&str>) -> bool {
        !self.ast.no_crossing() && self.cross().crossed_class(ty, name)
    }

    /// [`Cross::crossed_sid`].
    pub(crate) fn crossed_sid(&self, sid: crate::ssa::StructId) -> bool {
        !self.ast.no_crossing() && self.cross().crossed_sid(sid)
    }

    /// [`Cross::keys_vary_sid`].
    pub(crate) fn keys_vary_sid(&self, sid: crate::ssa::StructId) -> bool {
        !self.ast.no_crossing() && self.cross().keys_vary_sid(sid)
    }

    /// [`Cross::crossed_recv`].
    #[inline]
    pub(crate) fn crossed_recv(&self, recv: ExprId, name: Option<&str>) -> bool {
        !self.ast.no_crossing() && self.cross().crossed_recv(recv, name)
    }

    /// [`Cross::class_holds_unknown`].
    pub(crate) fn class_holds_unknown(&self, c: &str) -> bool {
        self.cross().class_holds_unknown(c)
    }
}

impl Cross<'_> {
    /// Whether a receiver of the checked type `ty` reads its field
    /// `name` (any field, for `None`) by name.
    pub(crate) fn crossed_type(&self, ty: Option<&crate::check::Type>, name: Option<&str>) -> bool {
        !self.ast.no_crossing() && self.crossed_class(ty, name)
    }

    /// [`Self::crossed_type`] in a program with some crossing.
    #[inline(never)]
    fn crossed_class(&self, ty: Option<&crate::check::Type>, name: Option<&str>) -> bool {
        let Some(mut ty) = ty else { return false };
        while let crate::check::Type::Nullable(t, _) = ty {
            ty = t;
        }
        let fields: Vec<&PropKey> = match ty {
            crate::check::Type::ClassRef(c) if self.ast.class_parents.contains_key(c) => {
                return self.crossed_name(c, name);
            }
            crate::check::Type::ClassRef(i) if !self.ast.iface_slots.witnesses.contains_key(i) => {
                let Some(l) = self.layout_of(i) else {
                    return false;
                };
                l.iter().map(|(k, _)| k).collect()
            }
            crate::check::Type::Struct(fs) => fs.iter().map(|(k, _)| k).collect(),
            _ => return false,
        };
        self.struct_crossed(&fields, name)
            || self.object_crossed(&fields, name, Self::crossed_name)
            || self.open_leads(&fields, name)
    }

    /// Whether a receiver of an object type laid out as `fields` may
    /// hold a value of some class whose fields it leads: an instance of
    /// that class lays them out where the object type reads them, but
    /// a value of the class type may be an object laid out otherwise,
    /// read (`name`, any field for `None`) by name as the class's own
    /// receivers read it.
    fn object_crossed(
        &self,
        fields: &[&PropKey],
        name: Option<&str>,
        by: impl Fn(&Self, &str, Option<&str>) -> bool,
    ) -> bool {
        if name.is_some_and(|n| !fields.iter().any(|k| **k == *n)) {
            return false;
        }
        let leads = |own: &[(PropKey, Type)]| {
            own.len() >= fields.len() && fields.iter().zip(own).all(|(f, (k, _))| *f == k)
        };
        (self.ast.class_parents.keys())
            .filter(|c| self.layout_of(c).is_some_and(leads))
            .any(|c| match name {
                Some(n) => by(self, c, Some(n)),
                None => fields.iter().any(|f| by(self, c, Some(&f.lossy()))),
            })
    }

    /// Whether a cell in a slot of the class layout `sid` may be laid
    /// out otherwise than the class: its release then walks the cell's
    /// own layout, found by its tag.
    fn crossed_sid(&self, sid: crate::ssa::StructId) -> bool {
        let mine = |c: &&String| matches!(self.aliases.get(*c), Some(Type::Obj(s)) if *s == sid);
        // an object type laid out as a class shares its layout, and a
        // cell in such a slot may be either's
        if self.struct_crossed_sid(sid) {
            return true;
        }
        if (self.ast.class_parents.keys()).any(|c| mine(&c)) {
            return (self.ast.class_parents.keys())
                .filter(mine)
                .any(|c| self.crossed_name(c, None));
        }
        let Some(own) = self.struct_layouts.get(sid.0 as usize) else {
            return false;
        };
        let fields: Vec<&PropKey> = own.iter().map(|(k, _)| k).collect();
        self.object_crossed(&fields, None, Self::crossed_name) || self.open_leads(&fields, None)
    }

    /// Whether a cell in a slot of the class layout `sid` may hold own
    /// keys the class does not lay out, or its own in another order:
    /// `Object.keys` and its kin then walk the cell itself.
    fn keys_vary_sid(&self, sid: crate::ssa::StructId) -> bool {
        let mine = |c: &&String| matches!(self.aliases.get(*c), Some(Type::Obj(s)) if *s == sid);
        let parents = &self.ast.class_parents;
        if self.struct_crossed_sid(sid) {
            return true;
        }
        if parents.keys().any(|c| mine(&c)) {
            let open = |c: &String| self.layout_of(c).is_some_and(|l| self.open_leads_layout(l));
            return (parents.keys())
                .filter(mine)
                .any(|c| self.keys_vary_class(c) || open(c));
        }
        // an object type a value of such a class reaches
        let Some(own) = self.struct_layouts.get(sid.0 as usize) else {
            return false;
        };
        let leads = |l: &[(PropKey, Type)]| {
            l.len() >= own.len() && own.iter().zip(l).all(|((f, _), (k, _))| f == k)
        };
        (parents.keys())
            .filter(|c| self.layout_of(c).is_some_and(leads))
            .any(|c| self.keys_vary_class(c))
            || self.open_leads_layout(own)
    }

    /// [`Self::keys_vary_sid`] for the class named `c`.
    fn keys_vary_class(&self, c: &str) -> bool {
        let parents = &self.ast.class_parents;
        let own = self.layout_of(c);
        let held =
            crate::check_assignable::class_crossing::held(parents, &self.ast.class_crossings, c);
        (held.iter())
            .filter(|h| !crate::ast::method_owner_is_in_chain(parents, c, h))
            .any(|h| match self.held_layout(h) {
                Some(Some(l)) => !keys(Some(l)).eq(keys(own)),
                _ => true,
            })
    }

    /// [`Self::crossed_class`] for the class named `c`: an object it
    /// holds, or a spread literal whose fields its own lead.
    fn crossed_name(&self, c: &str, name: Option<&str>) -> bool {
        self.held_crossed(c, name)
            || self.layout_of(c).is_some_and(|l| {
                let fields: Vec<&PropKey> = l.iter().map(|(k, _)| k).collect();
                self.open_leads(&fields, name)
            })
    }

    /// [`Self::crossed_name`] for the objects the class `c` holds.
    fn held_crossed(&self, c: &str, name: Option<&str>) -> bool {
        if !self.ast.class_parents.contains_key(c) {
            return false;
        }
        let Some(own) = self.layout_of(c) else {
            return false;
        };
        let at = match name {
            Some(n) => match own.iter().position(|(k, _)| *k == *n) {
                Some(i) => i..i + 1,
                None => return false,
            },
            None => 0..own.len(),
        };
        let parents = &self.ast.class_parents;
        let held =
            crate::check_assignable::class_crossing::held(parents, &self.ast.class_crossings, c);
        let mine = |h: &String| crate::ast::method_owner_is_in_chain(parents, c, h);
        held.iter()
            .filter(|h| !mine(h))
            .any(|h| match self.held_layout(h) {
                Some(Some(l)) => !keys(l.get(at.clone())).eq(keys(own.get(at.clone()))),
                Some(None) => false,
                None => true,
            })
    }

    /// [`Self::crossed_type`] of the receiver `recv`, its own `this` in
    /// a body excepted.
    pub(crate) fn crossed_recv(&self, recv: ExprId, name: Option<&str>) -> bool {
        if self.ast.no_crossing() {
            return false;
        }
        let this = match self.ast.get_expr(recv) {
            Expr::This => true,
            Expr::Ident(n) => n == "__this",
            _ => false,
        };
        !this && self.crossed_type(self.expr_types.get(&recv), name)
    }

    /// Whether an object of no known layout may stand behind the class
    /// `c`: every receiver of it then reads each member by name.
    fn class_holds_unknown(&self, c: &str) -> bool {
        let parents = &self.ast.class_parents;
        let held =
            crate::check_assignable::class_crossing::held(parents, &self.ast.class_crossings, c);
        let object = crate::check_assignable::class_crossing::behind_object;
        (held.iter()).any(|h| object(h).is_some() && self.held_layout(h).is_none())
    }

    /// The layout the objects noted as `source` are laid out with:
    /// `Some(None)` when the receiver's class's fields lead it, `None`
    /// when it is not known.
    fn held_layout(&self, source: &str) -> Option<Option<&[(PropKey, Type)]>> {
        let Some((iface, laid)) = crate::check_assignable::class_crossing::behind_object(source)
        else {
            return self.layout_of(source).map(Some);
        };
        // a value of an interface with witness rows may be an object
        // laid out in any order: the rows read its fields by name
        if !laid || self.ast.iface_slots.witnesses.contains_key(iface) {
            return None;
        }
        Some(self.layout_of(iface))
    }

    /// The layout the class or object type `name` is allocated with.
    pub(crate) fn layout_of(&self, name: &str) -> Option<&[(PropKey, Type)]> {
        match self.aliases.get(name)? {
            Type::Obj(sid) => self.struct_layouts.get(sid.0 as usize).map(Vec::as_slice),
            _ => None,
        }
    }
}

/// The field names of a run of a layout; the widths of a field's slot
/// are settled across the classes a value crosses between, and a field
/// a write leaves holding another kind is read through its exotic bit.
fn keys(run: Option<&[(PropKey, Type)]>) -> impl Iterator<Item = Option<&PropKey>> {
    let run = run.map(|r| r.iter().map(|(k, _)| k));
    let missing = run.is_none().then_some(None);
    run.into_iter().flatten().map(Some).chain(missing)
}
