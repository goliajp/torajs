//! Which of `URL` and `URLSearchParams` a program gets, and under which
//! names. Decided before any class that reads `URLSearchParams` is
//! injected (a `Request` body may be one), so that class branches on
//! exactly the class the `url` injection then declares.

use super::super::super::{Ast, Expr, toplevel_binds};
use super::super::url_hidden::{self, INTERNAL, INTERNAL_PARAMS};
use super::{NAME, PARAMS, SEARCH_PARAMS};

#[derive(Clone, Copy)]
pub(in super::super) struct Plan {
    /// The program reads the `url` module's hidden bindings.
    pub(super) hidden: bool,
    pub(super) hidden_params: bool,
    /// `URL` is injected, declared as `url_name`.
    pub(super) url: bool,
    pub(super) url_name: &'static str,
    /// `URLSearchParams` is injected, declared as `params_name`.
    pub(super) with_params: bool,
    pub(super) params_name: &'static str,
}

impl Plan {
    /// The name the injected `URLSearchParams` is declared as, if the
    /// program gets it.
    pub(in super::super) fn params(&self) -> Option<&'static str> {
        self.with_params.then_some(self.params_name)
    }
}

/// Run only for a program that spells `URL`, `URLSearchParams` or
/// `searchParams` (the entry scan of `injected_globals`); `params` says
/// it spells either of the last two, `spelled` that it spells
/// `URLSearchParams`, without which no read of it can be free. Drops
/// the `url` module's aliases of the hidden bindings.
pub(in super::super) fn plan(ast: &mut Ast, params: bool, spelled: bool) -> Plan {
    let (hidden, hidden_params) = url_hidden::take_aliases(ast);
    // a class the program declares under the global name itself takes
    // the injected one's name away, which is then declared as the
    // internal one
    let url_name = if unclaimed(ast, NAME) { NAME } else { INTERNAL };
    let url = hidden || (url_name == NAME && super::super::read_free(ast, NAME));
    let params_name = if unclaimed(ast, PARAMS) {
        PARAMS
    } else {
        INTERNAL_PARAMS
    };
    let with_params = params
        && (hidden_params
            || (params_name == PARAMS && spelled && super::super::read_free(ast, PARAMS))
            || (url && reads_search_params(ast)));
    Plan {
        hidden,
        hidden_params,
        url,
        url_name,
        with_params,
        params_name,
    }
}

/// The program has no binding or class of its own named `name`.
fn unclaimed(ast: &Ast, name: &str) -> bool {
    !toplevel_binds(ast, name) && !declares_class(ast, name)
}

/// Some member named `searchParams` is read by name, or the program
/// spells the name as a string a computed key may read it by.
fn reads_search_params(ast: &Ast) -> bool {
    (ast.exprs.iter()).any(|e| match e {
        Expr::Member { name, .. } => name == SEARCH_PARAMS,
        Expr::String(s) => s == SEARCH_PARAMS,
        _ => false,
    })
}

/// Some class declaration anywhere in the program is named `name`: a
/// nested one is hoisted to the top level later, where it would
/// collide with the injected class.
fn declares_class(ast: &Ast, name: &str) -> bool {
    let mut counts = std::collections::HashMap::new();
    let arrow_bodies = ast.exprs.iter().filter_map(|e| match e {
        Expr::ArrowFn { body, .. } => Some(body),
        _ => None,
    });
    for s in ast.stmts.iter().chain(arrow_bodies.flatten()) {
        super::super::super::hoist_nested_classes_census::count_class_decl_names(s, &mut counts);
    }
    counts.contains_key(name)
}

#[cfg(test)]
mod tests {
    use super::plan;
    use crate::ast::Ast;
    use crate::{lexer, parser};

    fn params(src: &str) -> Option<&'static str> {
        let tokens = lexer::tokenize(src).expect("lexes");
        let mut ast: Ast = parser::parse(src, &tokens).expect("parses");
        let spelled = src.contains("URLSearchParams");
        plan(&mut ast, true, spelled).params()
    }

    #[test]
    fn search_params_alone_bring_the_class() {
        let read = "const p = new URL(\"http://a/?x=1\").searchParams;\n";
        assert_eq!(params(read), Some("URLSearchParams"));
        let own = "class URLSearchParams {}\nnew URL(\"http://a/\").searchParams;\n";
        assert_eq!(params(own), Some("__URLSearchParams_global"));
        assert_eq!(
            params("const o = { searchParams: 1 };\no.searchParams;\n"),
            None
        );
        assert_eq!(
            params("new URLSearchParams(\"a=1\");\n"),
            Some("URLSearchParams")
        );
    }
}
