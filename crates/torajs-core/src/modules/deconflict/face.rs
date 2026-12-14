use std::collections::{HashMap, HashSet};

use crate::ast::{Ast, Stmt};

use super::{class_rename, is_class_decl, rebinds_elsewhere, rename_top_decl};

/// 427-01 — the P13-S4b face rename (`const a = …; export { a as b }`
/// injects under `b`), hoisted from walk time into the census: the
/// walk-time rename only followed a fn's self-references, so a
/// SIBLING decl reading the original spelling (`export const c =
/// a * 2`) broke. Routing the rename through the census's arena
/// rewrite follows every reference; the re-keyed map (value == decl
/// name) makes the walk skip its shallow rename. Declines — keeping
/// the walk-time behavior — when the lib rebinds either spelling
/// anywhere (blind-rewrite soundness on the old name; a rebound FACE
/// would capture the rewritten references).
#[allow(clippy::too_many_arguments)]
pub(super) fn hoist_face_rename(
    ast: &mut Ast,
    lib_section: &mut [Stmt],
    lib_expr_offset: usize,
    i: usize,
    name: &str,
    bare_face: &Option<String>,
    bare_exports: &mut HashMap<String, String>,
    mangles: &mut HashMap<String, String>,
    delta: &class_rename::LibTableDelta,
    hidden: &HashSet<String>,
    hidden_inject: &mut HashSet<String>,
) {
    let Some(face) = bare_face else { return };
    if face == name
        || rebinds_elsewhere(ast, lib_section, lib_expr_offset, i, name)
        || rebinds_elsewhere(ast, lib_section, lib_expr_offset, i, face)
        || (is_class_decl(&lib_section[i]) && class_rename::type_param_shadows(lib_section, name))
    {
        return;
    }
    rename_top_decl(&mut lib_section[i], face);
    copy_fn_name_tables(ast, name, face);
    if is_class_decl(&lib_section[i]) {
        // The baked artifacts follow a face rename.
        class_rename::rename_class_artifacts(
            ast,
            lib_section,
            lib_expr_offset,
            i,
            name,
            face,
            delta,
            hidden,
            hidden_inject,
        );
    }
    bare_exports.remove(name);
    bare_exports.insert(face.clone(), face.clone());
    mangles.insert(name.to_string(), face.clone());
}

/// COPY the parser-filled name-keyed fn tables onto the mangle. Not
/// a move: the original spelling may belong to the ENTRY's same-named
/// fn (the very collision that forced this mangle) or re-appear when
/// the lib re-parses for a later request; a leftover entry with no
/// matching decl is a no-op for every consumer.
pub(super) fn copy_fn_name_tables(ast: &mut Ast, old: &str, new: &str) {
    if ast.async_fns.contains(old) {
        ast.async_fns.insert(new.to_string());
    }
    if ast.async_generator_fns.contains(old) {
        ast.async_generator_fns.insert(new.to_string());
    }
    if let Some(&n) = ast.gen_param_destr_prefix.get(old) {
        ast.gen_param_destr_prefix.insert(new.to_string(), n);
    }
}
