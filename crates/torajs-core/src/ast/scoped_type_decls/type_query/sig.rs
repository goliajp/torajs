//! A function binding's signature reads its queries where the function
//! does: a parameter annotation in the parameter scope, the return
//! annotation in the body's lexical scope (the scopes
//! `Hoist::function` gives the signature itself), not in the scope
//! that declares the function.

use std::collections::HashMap;

use super::collect::{Collect, Kind, Sig};
use super::{Value, Values, param_ann};
use crate::ast::scalar_alias_spell::inline_ann;

impl Values {
    /// The frame one scope's bindings settle in: the annotations as
    /// written, each function binding's signature with its queries
    /// answered. Answers each such signature.
    pub(super) fn raw_frame(
        &self,
        c: &Collect<'_>,
        vars: &HashMap<String, Value>,
        names: &HashMap<String, String>,
    ) -> (Values, HashMap<String, String>) {
        let mut raw = self.push(vars.clone());
        let mut answered = HashMap::new();
        // a signature that reads another function binding settles once
        // that one has
        for _ in 0..c.sigs.len() {
            let now: HashMap<String, String> = c
                .sigs
                .iter()
                .map(|(n, s)| (n.clone(), raw.sig(c, s, names)))
                .collect();
            if now == answered {
                break;
            }
            answered = now;
            let mut next = vars.clone();
            for (n, a) in &answered {
                if !c.fallback.contains_key(n) {
                    next.insert(n.clone(), Value::Ann(a.clone()));
                }
            }
            raw = self.push(next);
        }
        (raw, answered)
    }

    fn sig(&self, c: &Collect<'_>, s: &Sig<'_>, names: &HashMap<String, String>) -> String {
        // read here, the body's own type declarations have no spelling
        let callable = Collect::new(c.exprs, c.async_fns, Kind::Callable).hiding(s.body);
        let params = self.callable(callable, (s.params, s.body), (names, names));
        let lexical = Collect::new(c.exprs, c.async_fns, Kind::Lexical).hiding(s.body);
        let body = params.lexical(lexical, s.body, names);
        let ret = body.answer(&s.ret, names);
        s.spelled(|p| params.answer(&param_ann(p), names), ret)
    }

    fn answer(&self, ann: &str, names: &HashMap<String, String>) -> String {
        let spelled = inline_ann(ann, names);
        let mut ok = true;
        self.rewrite(spelled.as_deref().unwrap_or(ann), 0, &mut ok)
    }
}
