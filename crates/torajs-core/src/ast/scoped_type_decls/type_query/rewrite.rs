//! Answering the queries in one annotation from the bindings in view.

use super::{TYPE_QUERY, Value, Values};
use crate::ast::type_ann::kw;

const INSTANCE_TYPE: &str = "InstanceType<";

/// The longest answer a query reads before it reads `any`: signatures
/// that each read the next more than once would otherwise double the
/// answer per step around their ring.
const MAX_ANSWER: usize = 1 << 16;

impl Values {
    fn lookup(&self, name: &str) -> Option<&Value> {
        let mut f = self.frame.as_deref();
        while let Some(fr) = f {
            if let Some(v) = fr.vars.get(name) {
                return Some(v);
            }
            f = fr.parent.as_deref();
        }
        None
    }

    pub(super) fn rewrite(&self, ann: &str, depth: u8, ok: &mut bool) -> String {
        self.rewrite_within(ann, depth, MAX_ANSWER, ok)
            .unwrap_or_else(|| {
                *ok = false;
                kw::any()
            })
    }

    /// `None` once the answer outgrows `room`, which bounds the work
    /// too: a child gets only the room its parent has left.
    fn rewrite_within(&self, ann: &str, depth: u8, room: usize, ok: &mut bool) -> Option<String> {
        let mut out = String::with_capacity(ann.len());
        let mut rest = ann;
        while let Some(i) = rest.find(TYPE_QUERY) {
            let after = &rest[i + TYPE_QUERY.len()..];
            let Some(j) = after.find(')') else {
                break;
            };
            let (head, name, tail) = (&rest[..i], &after[..j], &after[j + 1..]);
            let v = self.lookup(name);
            if let (Some(Value::Class(spelled)), Some(h)) = (v, head.strip_suffix(INSTANCE_TYPE))
                && let Some(t) = tail.strip_prefix('>')
            {
                out.push_str(h);
                out.push_str(spelled);
                rest = t;
                continue;
            }
            out.push_str(head);
            match v {
                Some(Value::Class(_)) => out.push_str(kw::ANY),
                Some(Value::Ann(a)) if depth < 8 => {
                    let left = room.checked_sub(out.len())?;
                    out.push_str(&self.rewrite_within(a, depth + 1, left, ok)?);
                }
                _ => {
                    *ok = false;
                    out.push_str(kw::ANY);
                }
            }
            rest = tail;
        }
        out.push_str(rest);
        (out.len() <= room).then_some(out)
    }
}
