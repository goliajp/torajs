//! The type names a point of the scoped type declaration hoist sees.

use std::cell::Cell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use super::super::scalar_alias_spell::{inline_ann, type_words};
use super::super::{Ast, Stmt};
use super::stream_names::StreamTypeNames;
use super::type_arg_defaults::{self, InScope};
use super::type_query;

/// The type names visible at a point: the nested declarations in scope
/// (source name to unique name, and a type parameter spelled anew to
/// its new name), the type parameters in scope by the name they are
/// spelled, each with an id no other parameter has, and the
/// declarations in scope by the name a reference spells once renamed,
/// for their defaults; and the value bindings a type query reads.
/// Before bindings are tracked, `waiting` holds the nested declarations
/// in scope that stay in place for the tracking walk.
#[derive(Clone, Default)]
pub(super) struct Env {
    pub(super) names: HashMap<String, String>,
    pub(super) tparams: HashMap<String, usize>,
    pub(super) defaults: InScope,
    pub(super) values: type_query::Values,
    pub(super) waiting: HashSet<String>,
    /// the id the next type parameter takes, shared by every scope
    next_id: Rc<Cell<usize>>,
}

impl Env {
    pub(super) fn under_tparams(&self, tparams: &[String]) -> Env {
        let mut e = self.clone();
        for t in tparams {
            e.names.remove(t);
            e.waiting.remove(t);
            e.defaults.remove(t);
            let id = e.next_id.get();
            e.next_id.set(id + 1);
            e.tparams.insert(t.clone(), id);
        }
        e
    }

    /// Whether a default in scope names `t` other than as a parameter
    /// of its own declaration: written into an annotation where a type
    /// parameter spelled `t` is in scope, it would read as that one.
    pub(super) fn default_names(&self, t: &str) -> bool {
        self.defaults.values().flatten().any(|d| {
            !d.params.iter().any(|p| p.name == t)
                && (d.params.iter().flat_map(|p| p.default.as_deref()))
                    .any(|a| type_words(a).any(|w| w == t))
        })
    }

    /// Whether `w`, as an annotation in this scope spells it, is a type
    /// parameter.
    pub(super) fn is_tparam(&self, w: &str) -> bool {
        let spelled = self.names.get(w).map_or(w, String::as_str);
        self.tparams.contains_key(spelled)
    }

    /// Spell `ann` in this scope: its type names and omitted type
    /// arguments first, then its queries, whose answers are already
    /// spelled where they were declared and must not meet this scope's
    /// names.
    pub(super) fn sub(&self, ann: &mut String) {
        if !self.names.is_empty()
            && let Some(a) = inline_ann(ann, &self.names)
        {
            *ann = a;
        }
        if !self.defaults.is_empty()
            && let Some(a) = type_arg_defaults::fill_ann(&self.defaults, ann)
        {
            *ann = a;
        }
        self.values.note_streams(StreamTypeNames::of(ann, self));
        self.values.resolve(ann);
    }

    /// A declaration's own annotation: when it is a lone query with
    /// nothing to answer, the declaration keeps its initializer's type.
    pub(super) fn sub_decl(&self, ann: &mut Option<String>) {
        if let Some(a) = ann
            && type_query::lone_query(a)
            && !self.values.resolve(&mut a.clone())
        {
            *ann = None;
            return;
        }
        self.sub_opt(ann);
    }

    /// The declarations directly in `lists` come into scope: a class
    /// under its name, shadowing an outer nested type declaration of
    /// it, a type declaration under the name the hoist gave it. Their
    /// defaults are read here, in the scope they are declared in: the
    /// names first, then the references, so one naming a sibling reads
    /// the sibling's with its names already resolved.
    pub(super) fn declare_defaults(&mut self, ast: &Ast, lists: &[&Vec<Stmt>]) {
        let mut keys = Vec::new();
        for (name, is_type, d) in type_arg_defaults::scope_decls(ast, lists) {
            let key = match is_type {
                true => self.names.get(&name).cloned().unwrap_or(name),
                false => {
                    self.names.remove(&name);
                    name
                }
            };
            keys.push(key.clone());
            self.defaults.insert(key, d);
        }
        for fill in [false, true] {
            let pass = match fill {
                true => self.defaults.clone(),
                false => InScope::new(),
            };
            for key in &keys {
                let Some(Some(d)) = self.defaults.get(key) else {
                    continue;
                };
                let read = type_arg_defaults::read_in_scope(d, self, &pass);
                self.defaults.insert(key.clone(), Some(Rc::new(read)));
            }
        }
    }

    pub(super) fn sub_opt(&self, ann: &mut Option<String>) {
        if let Some(a) = ann {
            self.sub(a);
        }
    }
}
