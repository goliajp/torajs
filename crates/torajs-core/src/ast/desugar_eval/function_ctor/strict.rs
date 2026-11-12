//! The §15.2.1 strict-mode early errors a dynamic function's body can
//! raise at creation time (§20.2.1.1 steps 17/22), read either off the
//! body / parameter TEXT before the parse (for the shapes the parser
//! refuses outright) or off the parsed declaration after it.

use super::super::super::{Ast, Expr, Stmt};
use crate::lexer::{self, Token};

/// Whether the body text's directive prologue opens with a
/// 'use strict' directive (either quote form). First-statement-only is
/// the §11.2.1 shape every test262 case uses; a directive buried
/// after other directives is a recorded non-detection (stays sloppy
/// here → no early error → the loud paths keep it).
pub(super) fn body_prologue_strict(body: &str) -> bool {
    let t = body.trim_start();
    t.starts_with("'use strict'") || t.starts_with("\"use strict\"")
}

/// The names §15.2.1 refuses as a parameter of a strict function —
/// `eval` / `arguments` (§13.1.1) plus the §12.7.2 future reserved
/// words.
const FUTURE_RESERVED: &[&str] = &[
    "eval",
    "arguments",
    "implements",
    "interface",
    "let",
    "package",
    "private",
    "protected",
    "public",
    "static",
    "yield",
];

/// The same rule read off the parameter TEXT, for the names the parser
/// refuses before a declaration can be handed back. Splitting on commas
/// is the spec's own assembly (step 16 joins the argument strings with
/// commas), and only a segment that is EXACTLY the bare name counts, so
/// the legal `function f(a = eval)` stays untouched.
pub(super) fn strict_param_name_error(params: &str) -> Option<String> {
    params
        .split(',')
        .map(str::trim)
        .find(|seg| FUTURE_RESERVED.contains(seg))
        .map(|name| format!("dynamic function: `{name}` as a parameter name in strict mode"))
}

/// §15.2.1 strict early errors detectable on the synthesized decl:
/// duplicate parameter names, `eval` / `arguments` / a future
/// reserved word as a parameter name, and assignment (or ++/--) to
/// `eval` / `arguments` anywhere in the body — the parse appended
/// every body expression after `arena_before`, so the arena tail scan
/// sees all depths (same posture as the `this` scan).
pub(super) fn strict_early_error(
    parsed: &[Stmt],
    ast: &Ast,
    arena_before: usize,
) -> Option<String> {
    let [Stmt::FnDecl { params, .. }] = parsed else {
        return None;
    };
    let mut seen: Vec<&str> = Vec::new();
    for p in params {
        let name = &p.name;
        if seen.contains(&name.as_str()) {
            return Some(format!("dynamic function: duplicate parameter `{name}`"));
        }
        if FUTURE_RESERVED.contains(&name.as_str()) {
            return Some(format!(
                "dynamic function: `{name}` as a parameter name in strict mode"
            ));
        }
        seen.push(name);
    }
    for e in &ast.exprs[arena_before..] {
        let target = match e {
            Expr::Assign { target, .. } => target,
            Expr::PostIncr { target, .. } => target,
            _ => continue,
        };
        if let Expr::Ident(n) = ast.get_expr(*target)
            && (n == "eval" || n == "arguments")
        {
            return Some(format!(
                "dynamic function: assignment to `{n}` in strict mode"
            ));
        }
    }
    None
}

/// Whether the body text lexes a BARE `with` identifier token — one
/// that is neither a member name (`x.with`) nor an object key
/// (`{ with: 1 }`), the two positions where strict mode still allows
/// the word. A "with" inside a string or comment never lexes as an
/// Ident, so no textual false positives.
pub(super) fn body_lexes_bare_with(body: &str) -> bool {
    let Ok(ts) = lexer::tokenize_script(body) else {
        return false;
    };
    ts.iter().enumerate().any(|(idx, s)| {
        matches!(&s.token, Token::Ident(n) if n == "with")
            && !matches!(idx.checked_sub(1).map(|p| &ts[p].token), Some(Token::Dot))
            && !matches!(ts.get(idx + 1).map(|n| &n.token), Some(Token::Colon))
    })
}
