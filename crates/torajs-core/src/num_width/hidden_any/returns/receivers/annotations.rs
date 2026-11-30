//! What an annotation on a receiver the checker types `any` says of
//! the values it types: the classes, the builtin types, or neither.

use super::super::builtins::{self, Arm, scalar_kind};
use super::super::kinds::{Kind, Kinds};
use super::{DEPTH, Receiver};
use crate::ast::type_ann::{array, kw, marker};
use crate::check::Type;
use crate::num_width::Analysis;
use crate::num_width::hidden_any::Graph;

impl Graph<'_> {
    /// What annotation `ann` says of the values it types.
    pub(super) fn classify(&self, a: &Analysis<'_>, ann: &str, depth: u8) -> Receiver {
        // a parameter's annotation spells a union `__union(A|B)` and an
        // optional type `__undef(A)` (or another nullish marker)
        let mut ann = ann.trim();
        while let Some(inner) =
            crate::ast::type_ann::nullish::nullish_inner(ann).or_else(|| marker::union_body(ann))
        {
            ann = inner.trim();
        }
        // an array arm (`string[]`) is a builtin; a tuple, a function
        // type, an object type or a generic is not read
        if ann
            .replace("[]", "")
            .contains(['(', ')', '<', '>', '{', '}', '[', ']', '&'])
        {
            return Receiver::Unknown;
        }
        let (mut classes, mut builtins) = (Vec::new(), Vec::new());
        for arm in ann.split('|').map(str::trim) {
            if matches!(arm, kw::NULL | kw::UNDEFINED) {
                continue;
            }
            if let Some(el) = array::suffix_array_elem(arm) {
                builtins.push(Arm::Array(self.elements(a, el.trim(), depth)));
            } else if let Some(k) = scalar_kind(arm) {
                builtins.push(Arm::Scalar(k));
            } else if a.ast.class_parents.contains_key(arm) || self.lookups(a).structs.contains(arm)
            {
                classes.push(Type::ClassRef(arm.to_string()));
            } else if let Some(t) = self.lookups(a).aliases.get(arm)
                && depth < DEPTH
            {
                match self.classify(a, t, depth + 1) {
                    Receiver::Classes(Type::Union(ts)) => classes.extend(ts),
                    Receiver::Classes(t) => classes.push(t),
                    Receiver::Builtin(arms) => builtins.extend(arms),
                    Receiver::Traced => {}
                    Receiver::Unknown => return Receiver::Unknown,
                }
            } else {
                return Receiver::Unknown;
            }
        }
        match (classes.len(), builtins.is_empty()) {
            (0, false) => Receiver::Builtin(builtins),
            (0, true) => Receiver::Traced,
            (_, false) => Receiver::Unknown,
            (1, true) => Receiver::Classes(classes.remove(0)),
            _ => Receiver::Classes(Type::Union(classes)),
        }
    }

    /// The kinds of the elements of an array annotated `el[]`.
    fn elements(&self, a: &Analysis<'_>, el: &str, depth: u8) -> Kinds {
        let l = self.lookups(a);
        if let Some(k) = scalar_kind(el) {
            return Kinds::one(k);
        }
        if array::suffix_array_elem(el).is_some()
            || a.ast.class_parents.contains_key(el)
            || l.structs.contains(el)
        {
            return Kinds::one(Kind::Other);
        }
        match l.aliases.get(el) {
            Some(t) if depth < DEPTH => match self.classify(a, t, depth + 1) {
                Receiver::Builtin(arms) => builtins::values(&arms),
                Receiver::Classes(_) => Kinds::one(Kind::Other),
                Receiver::Traced | Receiver::Unknown => Kinds::ANY,
            },
            // `any`, `unknown`, an interface, a generic
            _ => Kinds::ANY,
        }
    }
}
