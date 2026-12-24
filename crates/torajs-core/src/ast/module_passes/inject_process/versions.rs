//! `process.version` and `process.versions`: two top-level bindings
//! that a read of either member reads, and, once the object is injected,
//! the object's own members over the same bindings, so a program that
//! reads the object and the member sees one `versions` object.
//!
//! `versions.node` is the Node release the bun release tr is checked
//! against reports, since that is the surface tr answers to: a package
//! that picks a Node path by testing it takes the path bun takes.
//! `versions.torajs` is tr's own version, as `navigator.userAgent`
//! answers it; there is no `bun` key, tr is not bun. The type is
//! Node's own open dictionary, so a probe of a key that is not there
//! (`process.versions.bun`) reads `undefined`, and a write is kept.
//! A program that reaches neither member pays nothing.

use super::super::super::{Ast, Expr, ExprId};
use super::super::builtin_calls::Shape;

/// The member names, and the bindings each one reads.
pub(super) const MEMBERS: [(&str, &str); 2] = [
    ("version", "__process_version"),
    ("versions", "__process_versions"),
];

/// The bindings, for the injected names the program must not spell.
pub(super) const OWN: [&str; 2] = [MEMBERS[0].1, MEMBERS[1].1];

const NODE: &str = "26.12.1";

const TYPE: &str = "Record<string, string | undefined>";

/// The binding `member` reads, if it is one of [`MEMBERS`].
pub(super) fn binding(member: &str) -> Option<&'static str> {
    (MEMBERS.iter()).find_map(|(m, b)| (*m == member).then_some(*b))
}

/// The object's methods that answer the object itself (`source`'s
/// listener methods `return this`), so a member read off their call
/// is one off the object.
const ANSWER_SELF: [&str; 8] = [
    "on",
    "once",
    "off",
    "addListener",
    "prependListener",
    "prependOnceListener",
    "removeListener",
    "removeAllListeners",
];

/// Whether the injected object's read `site` may reach one of
/// [`MEMBERS`]: it is read as a value (an alias, a destructuring, a
/// computed key, an optional chain), it is the receiver of one of
/// them, or of a method that answers the object again
/// (`process.on("exit", f).versions`). A receiver of any other member
/// reaches only that member.
pub(super) fn reached(ast: &Ast, shape: &Shape, site: ExprId) -> bool {
    match shape.member_of.get(&site) {
        None => true,
        Some(m) => matches!(ast.get_expr(*m), Expr::Member { name, .. }
            if binding(name).is_some() || ANSWER_SELF.contains(&name.as_str())),
    }
}

/// The bindings' declarations.
pub(super) fn decls() -> String {
    format!(
        "const {}: string = \"v{NODE}\";\nconst {}: {TYPE} = {{ node: \"{NODE}\", torajs: \"{}\" }};\n",
        MEMBERS[0].1,
        MEMBERS[1].1,
        env!("CARGO_PKG_VERSION"),
    )
}

/// The object's members over the bindings, which go after its
/// `platform` in `src`.
pub(super) fn with_fields(src: &str) -> String {
    const PLATFORM: &str = "  platform: string = __torajs_process.platform;\n";
    let fields = format!(
        "{PLATFORM}  version: string = {};\n  versions: {TYPE} = {};\n",
        MEMBERS[0].1, MEMBERS[1].1
    );
    src.replacen(PLATFORM, &fields, 1)
}
