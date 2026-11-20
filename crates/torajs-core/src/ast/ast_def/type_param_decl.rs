//! A declared type parameter as written: `const in out T extends C = D`,
//! and the lists of the generic declarations.

use std::collections::HashMap;

use crate::ast::ExprId;
use crate::ast::type_ann::subst::ann_substitute;

/// One entry of a type-parameter list. `constraint` and `default` are
/// annotation strings in the parser's encoding; the modifiers are kept
/// as written (variance and `const` do not change the runtime value).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TypeParamDecl {
    pub name: String,
    pub constraint: Option<String>,
    pub default: Option<String>,
    pub is_const: bool,
    pub is_in: bool,
    pub is_out: bool,
}

/// The type-parameter lists of the generic declarations. A class's
/// is under its `decl_id`, which a rename (a module's class
/// deconflicted) carries along and two classes of one name do not
/// share. A `type` or `interface` declaration has no identity but its
/// name: its list is under the name, `None` when more than one generic
/// declaration spells it.
///
/// The parameters a `new` written without type arguments has no
/// inference for take their defaults (TS spec §4.15.2): `news` holds
/// each `new` of a class with defaults, for the call inference to fall
/// back on after the arguments and the contextual type, and for a
/// specialization of a body around the `new` to tell which names in a
/// default are that body's.
///
/// A class's heritage type arguments are under its `decl_id` as well
/// (`heritage`), with the parent's defaults written in: two classes of
/// one name in two scopes each extend their own parent.
#[derive(PartialEq, Debug, Clone, Default)]
pub struct DeclTypeParams {
    pub types: HashMap<String, Option<Vec<TypeParamDecl>>>,
    pub classes: HashMap<u32, Vec<TypeParamDecl>>,
    pub news: HashMap<ExprId, NewDefaults>,
    pub heritage: HashMap<u32, Vec<String>>,
    /// the heritage arguments just parsed, for the class whose
    /// `decl_id` is minted next
    pub pending_heritage: Option<Vec<String>>,
}

impl DeclTypeParams {
    /// The annotation strings a rewrite of every annotation in the
    /// program reaches: the heritage arguments and the defaults of
    /// each `new`.
    pub fn anns_mut(&mut self) -> impl Iterator<Item = &mut String> {
        let news = (self.news.values_mut()).flat_map(|n| n.defaults.iter_mut().flatten());
        self.heritage.values_mut().flatten().chain(news)
    }
}

/// A `new` of a class whose list has defaults. Its first `written`
/// type arguments are as written, in the scope of the `new`; the rest
/// are `defaults`, read in the scope of the class, where a default
/// names the class's earlier `params` and, of the type parameters in
/// scope, only those in `open`: the parameters of a body around the
/// class declaration that are still the same parameters at the `new`.
/// Any other word of a default means what it means at the class, even
/// when a type parameter around the `new` spells it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewDefaults {
    pub params: Vec<String>,
    pub defaults: Vec<Option<String>>,
    pub written: usize,
    pub open: Vec<String>,
}

impl NewDefaults {
    /// This `new` in a specialization of a body around it, `subst`
    /// naming that body's type parameters: of those, a default has
    /// only its `open` ones replaced.
    pub fn specialize(&self, subst: &[(String, String)]) -> NewDefaults {
        let subst = self.open_subst(subst);
        let defaults = (self.defaults.iter())
            .map(|d| d.as_deref().map(|a| ann_substitute(a, &subst)))
            .collect();
        let open = (self.open.iter())
            .filter(|n| !subst.iter().any(|(from, _)| from == *n))
            .cloned()
            .collect();
        NewDefaults {
            defaults,
            open,
            ..self.clone()
        }
    }

    /// The type arguments `args` of this `new`, written and completed,
    /// in a specialization of a body around it: a written argument is
    /// spelled in the scope of the `new`, every name in it replaced; a
    /// completed one is its default again, with the class's parameters
    /// before it replaced by their arguments and the `open` ones by
    /// `subst`.
    pub fn specialize_args(&self, args: &[String], subst: &[(String, String)]) -> Vec<String> {
        let mut out: Vec<String> = (args.iter().take(self.written))
            .map(|a| ann_substitute(a, subst))
            .collect();
        let open = self.open_subst(subst);
        for (i, arg) in args.iter().enumerate().skip(self.written) {
            let Some(Some(default)) = self.defaults.get(i) else {
                out.push(ann_substitute(arg, subst));
                continue;
            };
            let own = (self.params.iter().cloned()).zip(out.iter().cloned());
            let both: Vec<(String, String)> = own.chain(open.iter().cloned()).collect();
            out.push(ann_substitute(default, &both));
        }
        out
    }

    fn open_subst(&self, subst: &[(String, String)]) -> Vec<(String, String)> {
        (subst.iter())
            .filter(|(from, _)| self.open.contains(from))
            .cloned()
            .collect()
    }
}
