//! The checker's reading of a literal type's annotation spelling
//! (`ast::type_ann::literal`): a marker resolves to [`Type::Literal`],
//! and a top-level type declaration's own record keeps its literal
//! types where its AST fields spell them widened.

use crate::ast::type_ann::literal::{parse_literal_marker, widen_literal_types};
use crate::check::Type;

/// The fields `ast` recorded, with their literal types, for the
/// top-level type declaration `name` whose AST fields are `fields`
/// (`Ast::literal_type_decls`). `None` when there is no such record or
/// it no longer widens to `fields` (a later pass rewrote them).
pub(crate) fn precise_decl_fields<'a>(
    ast: &'a crate::ast::Ast,
    name: &str,
    fields: &[(crate::ast::PropKey, String)],
) -> Option<&'a [(crate::ast::PropKey, String)]> {
    let precise = ast.literal_type_decls.get(name)?.as_deref()?;
    let same = precise.len() == fields.len()
        && precise
            .iter()
            .zip(fields)
            .all(|((pn, pt), (n, t))| pn == n && widen_literal_types(pt) == *t);
    same.then_some(precise)
}

/// The type a literal marker denotes.
pub(super) fn resolve_literal_marker(ann: &str) -> Option<Type> {
    parse_literal_marker(ann).map(Type::Literal)
}
