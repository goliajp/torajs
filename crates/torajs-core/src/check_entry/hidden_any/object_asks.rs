//! What a round asks of the program's objects: the fields that may be
//! stored a value of any kind (`super::obj_fields`), and the methods
//! that may return one with every declaration sharing their return slot
//! (`super::method_rets`).

use std::cell::OnceCell;
use std::collections::{HashMap, HashSet};

use super::super::Round;
use super::{extend_own, method_lits, method_rets, obj_fields, obj_rets, samename};
use crate::ast::type_ann::kw;
use crate::ast::{Ast, ExprId, PropKey};
use crate::check::Type;

pub(super) struct ObjectAsks {
    obj_rets: obj_rets::ObjRets,
    field_stores: obj_fields::FieldStores,
    /// read off the program the first time a round finds a function
    /// returning a value of any kind, which most programs never do; the
    /// program is always the one the asks were made `of` (the `ast`
    /// `settle_with` receives), as the cell keeps the first one read
    methods: OnceCell<method_rets::MethodRets>,
    /// field names whose held fields are respelled `any`, with the
    /// receivers' classes they are stored through
    obj_fields: HashMap<PropKey, obj_fields::Owners>,
    /// methods found returning an `any` value, by declaration (a
    /// specialization the mono pass made counts as the method it clones)
    method_found: HashSet<String>,
    /// the names those methods were found under, specializations apart
    found_names: HashSet<String>,
    /// every declaration a retype has handed `any` returns so far
    applied: method_rets::Family,
    /// the family [`Self::extend`] read off its round, for the retype
    /// of that same round
    pending: Option<method_rets::Family>,
    /// the classes each widened field name leaves as they are
    /// (`super::samename`), as of the last round
    kept: HashMap<PropKey, HashSet<String>>,
}

impl ObjectAsks {
    pub(super) fn of(ast: &Ast) -> Self {
        ObjectAsks {
            obj_rets: obj_rets::ObjRets::of(ast),
            field_stores: obj_fields::FieldStores::of(ast),
            methods: OnceCell::new(),
            obj_fields: HashMap::new(),
            method_found: HashSet::new(),
            found_names: HashSet::new(),
            applied: method_rets::Family::default(),
            pending: None,
            kept: HashMap::new(),
        }
    }

    /// Take a round's answers (its types, its crossings, and the
    /// functions the width pass finds returning a value of any kind,
    /// and the stores `writes` it hands a value of any kind): the
    /// functions found returning one, each with the annotation its
    /// return is spelled with, and whether an ask grew.
    /// Object literal values that a widened field name holds go to
    /// `fields`.
    pub(super) fn extend(
        &mut self,
        ast: &Ast,
        round: &Round,
        writes: &[ExprId],
        fields: &mut HashSet<ExprId>,
    ) -> (Vec<(String, String)>, bool) {
        let (types, mono) = (&round.0.1, &round.0.5);
        let rets = (mono.widths.hidden_any.rets.iter()).map(|f| (f.clone(), kw::any()));
        let found: Vec<(String, String)> = rets.chain(self.obj_rets.found(ast, types)).collect();
        let (before, names_before) = (self.method_found.len(), self.found_names.len());
        self.pending = None;
        if !found.is_empty() {
            let methods = self.methods(ast);
            let held: Vec<String> = (found.iter().map(|(f, _)| f))
                .filter(|f| methods.holds(f))
                .cloned()
                .collect();
            (self.method_found).extend(held.iter().map(|f| method_rets::generic_of(f).to_string()));
            self.found_names.extend(held);
        }
        // a specialization of a method already found asks for another
        // round only when the family it is retyped with has a declaration
        // no retype has handed `any` returns yet
        let methods_grew = self.method_found.len() > before
            || (self.found_names.len() > names_before && {
                let fam = self.family(ast, (types, &mono.mono_ast));
                let new = !within(&fam, &self.applied);
                self.pending = Some(fam);
                new
            });
        let names: HashSet<PropKey> = self.obj_fields.keys().cloned().collect();
        let mut lits = obj_fields::lit_values(ast, types, &names);
        let fields_grew = extend_fields(
            &mut self.obj_fields,
            self.field_stores.found(ast, types, mono, writes),
        );
        let kept_shrank = self.settle_kept(ast, types, &mono.mono_ast);
        if !lits.is_empty() {
            let layouts = samename::layout_values(ast, &self.kept);
            lits.retain(|v| !layouts.contains(v));
        }
        let grew = methods_grew | fields_grew | kept_shrank | extend_own(ast, fields, &lits);
        (found, grew)
    }

    /// Retype `r` for the asks taken so far, `types` and the
    /// specialized program `mono` being the last round's.
    pub(super) fn retype(
        &mut self,
        ast: &Ast,
        r: &mut Ast,
        (types, mono): (&HashMap<ExprId, Type>, &Ast),
    ) {
        if !self.method_found.is_empty() {
            let fam = (self.pending.take()).unwrap_or_else(|| self.family(ast, (types, mono)));
            method_rets::retype(r, &fam);
            absorb(&mut self.applied, fam);
        }
        (self.field_stores).retype(r, &self.obj_fields, &self.kept);
    }

    /// The declarations the methods found so far share their return
    /// slot with under a round's `types` and its program `mono`, with
    /// the closures of the literals filling their interfaces.
    fn family(
        &self,
        ast: &Ast,
        (types, mono): (&HashMap<ExprId, Type>, &Ast),
    ) -> method_rets::Family {
        let methods = self.methods(ast);
        let mut fam = methods.family(ast, (types, mono), self.method_found.iter());
        let lits = method_lits::closures(ast, types, methods.sources(), &fam);
        fam.fns.extend(lits);
        fam
    }

    fn methods(&self, ast: &Ast) -> &method_rets::MethodRets {
        self.methods
            .get_or_init(|| method_rets::MethodRets::of(ast))
    }

    /// Take the classes each widened field name leaves as they are
    /// (`super::samename`) under a round's `types` and the crossings of
    /// its program `mono`; true when a class the last round left was
    /// taken out. A class taken out once stays out: its field was
    /// respelled `any` for the rounds after, whose types no longer show
    /// what took it out.
    fn settle_kept(&mut self, ast: &Ast, types: &HashMap<ExprId, Type>, mono: &Ast) -> bool {
        let last = std::mem::take(&mut self.kept);
        let mut shrank = last
            .keys()
            .any(|k| self.obj_fields.get(k).is_none_or(Option::is_none));
        for (k, o) in &self.obj_fields {
            let Some(owners) = o else {
                continue;
            };
            let mut cs = samename::kept(ast, types, owners, &mono.class_crossings);
            if let Some(was) = last.get(k) {
                cs.retain(|c| was.contains(c));
                shrank |= cs.len() < was.len();
            }
            self.kept.insert(k.clone(), cs);
        }
        shrank
    }
}

/// Add `found` to `asked`; true when a name or a receiver's class was
/// new.
fn extend_fields(
    asked: &mut HashMap<PropKey, obj_fields::Owners>,
    found: HashMap<PropKey, obj_fields::Owners>,
) -> bool {
    let mut grew = false;
    for (k, o) in found {
        let Some(at) = asked.get_mut(&k) else {
            asked.insert(k, o);
            grew = true;
            continue;
        };
        match (at.as_mut(), o) {
            (None, _) => {}
            (Some(_), None) => {
                *at = None;
                grew = true;
            }
            (Some(cs), Some(os)) => {
                let before = cs.len();
                cs.extend(os);
                grew |= cs.len() > before;
            }
        }
    }
    grew
}

/// Whether every declaration of `fam` is one of `of`'s.
fn within(fam: &method_rets::Family, of: &method_rets::Family) -> bool {
    fam.fns.is_subset(&of.fns)
        && fam.getters.is_subset(&of.getters)
        && fam.members.is_subset(&of.members)
}

/// Add the declarations of `fam` to `to`.
fn absorb(to: &mut method_rets::Family, fam: method_rets::Family) {
    to.fns.extend(fam.fns);
    to.getters.extend(fam.getters);
    to.members.extend(fam.members);
}
