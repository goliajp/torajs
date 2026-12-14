//! A `type` or `interface` declared inside a function or a block is
//! scoped to that block (TS spec §3.10 / §7: type declarations are
//! block-scoped like `let`), and shadows a declaration of the same
//! name further out. Every reader downstream — the checker's type
//! tables, the alias inline, the lowering's alias registry — looks
//! type names up in one program-wide table built from the top-level
//! statements, so a nested declaration was never registered at all
//! (`unknown type`) and its name read as the outer declaration
//! (`type K = string` outside, `type K = number` inside: `const x: K
//! = 41` was a mismatch against `string`).
//!
//! This pass gives every nested type declaration a name of its own,
//! rewrites each annotation in its scope to that name, and moves the
//! declaration to the top level, where every table already looks. A
//! scope is a statement list (a function body, a block, a try or catch
//! body, the whole of a switch); a function's own signature sees the
//! declarations of its body where nothing outside declares the name. A
//! type parameter shadows an outer declaration of its name for the
//! signature and body it belongs to, and a nested declaration that
//! names an enclosing type parameter stays where it is: lifted out, the
//! parameter would mean nothing.
//!
//! The same walk writes in the type arguments a reference omits from
//! the declaration it names (`type_arg_defaults`), which is why it
//! also tracks the classes in scope.

use std::collections::{HashMap, HashSet};

use super::scalar_alias_spell::type_words;
use super::{Ast, Stmt};
use env::Env;
use stream_names::StreamTypeNames;

/// The type-declaration prelude every pipeline runs before anything
/// else reads a type name: enums become their alias and object, nested
/// type declarations move to the top level under names of their own,
/// and scalar and function-type aliases are inlined.
pub fn resolve_type_decls(ast: &mut Ast) -> Result<StreamTypeNames, String> {
    super::desugar_enums(ast)?;
    let streams = hoist_scoped_type_decls(ast);
    super::scalar_alias_inline::inline_scalar_aliases(ast);
    Ok(streams)
}

/// Answers the stream class names the annotations spell, which the
/// first walk has met: a second, tracking one sees the same ones.
fn hoist_scoped_type_decls(ast: &mut Ast) -> StreamTypeNames {
    let mut stmts = std::mem::take(&mut ast.stmts);
    let top = top_level_type_names(&stmts);
    let mut h = Hoist {
        taken: taken::program_type_names(ast, &stmts),
        top,
        hoisted: Vec::new(),
        spelled_class: false,
    };
    let mut env = Env::default();
    env.declare_defaults(ast, &[&stmts]);
    h.list(ast, &mut stmts, &env);
    stmts.append(&mut h.hoisted);
    let streams = env.values.streams();
    if env.values.seen() {
        let values = type_query::Values::tracking().declare(
            &ast.exprs,
            &ast.async_fns,
            std::iter::once(&stmts[..]),
            &HashMap::new(),
        );
        let mut env = Env::default();
        env.values = values;
        h.list(ast, &mut stmts, &env);
        stmts.append(&mut h.hoisted);
    }
    ast.local_class_spelled |= h.spelled_class;
    ast.stmts = stmts;
    streams
}

fn top_level_type_names(stmts: &[Stmt]) -> HashSet<String> {
    stmts
        .iter()
        .filter_map(|s| match s {
            Stmt::TypeDecl { name, .. } | Stmt::ClassDecl { name, .. } => Some(name.clone()),
            _ => None,
        })
        .collect()
}

struct Hoist {
    /// names a unique name must not collide with: every type name the
    /// program spells, and every name the hoist has made up
    taken: HashSet<String>,
    /// the type and class names the top level declares
    top: HashSet<String>,
    hoisted: Vec<Stmt>,
    /// a nested class declaration was given its `$$class` spelling
    spelled_class: bool,
}

impl Hoist {
    /// A nested class's name in type positions until the class hoist
    /// settles the name the class ends up with: the decl id is unique
    /// program-wide, so the final rewrite reads it in no scope.
    fn class_spelling(name: &str, decl_id: u32) -> String {
        format!("{name}$$class{decl_id}")
    }

    fn fresh(&mut self, name: &str) -> String {
        let mut n = 1usize;
        loop {
            let cand = format!("{name}$$scope{n}");
            if self.taken.insert(cand.clone()) {
                return cand;
            }
            n += 1;
        }
    }

    /// Name the type declarations directly in `list`, lift them out,
    /// and answer the environment the rest of the scope sees.
    fn declare(&mut self, ast: &mut Ast, lists: &mut [&mut Vec<Stmt>], env: &Env) -> Env {
        let inner = self.name_decls(ast, lists, env);
        self.lift(ast, lists, env, inner)
    }

    /// The type names `lists` declare, each given its unique name, and
    /// the declarations among them whose defaults come into scope.
    fn name_decls(&mut self, ast: &Ast, lists: &[&mut Vec<Stmt>], env: &Env) -> Env {
        let mut inner = env.clone();
        let waiting = waiting::waiting_decls(lists, env);
        for list in lists.iter() {
            for s in list.iter() {
                if let Stmt::ClassDecl { name, decl_id, .. } = s {
                    let spelled = Self::class_spelling(name, *decl_id);
                    self.spelled_class = true;
                    inner.names.insert(name.clone(), spelled);
                    continue;
                }
                let Stmt::TypeDecl {
                    name,
                    type_params,
                    fields,
                    ..
                } = s
                else {
                    continue;
                };
                // a declaration that stays in place still shadows an
                // outer one of its name for the rest of this scope; one
                // that reads a type query waits for the walk that tracks
                // the bindings it reads, which are this scope's
                inner.waiting.remove(name);
                if waiting.contains(name) {
                    inner.names.remove(name);
                    inner.waiting.insert(name.clone());
                } else if names_enclosing_tparam(fields, type_params, env) {
                    inner.names.remove(name);
                } else {
                    let fresh = self.fresh(name);
                    inner.names.insert(name.clone(), fresh);
                }
            }
        }
        let read: Vec<&Vec<Stmt>> = lists.iter().map(|l| &**l).collect();
        inner.declare_defaults(ast, &read);
        inner
    }

    /// Settle the bindings of `lists` under the names `inner` gives,
    /// and move each declaration given a new name to the top level.
    fn lift(
        &mut self,
        ast: &mut Ast,
        lists: &mut [&mut Vec<Stmt>],
        env: &Env,
        mut inner: Env,
    ) -> Env {
        inner.values = env.values.declare(
            &ast.exprs,
            &ast.async_fns,
            lists.iter().map(|l| &l[..]),
            &inner.names,
        );
        for list in lists.iter_mut() {
            let mut kept = Vec::with_capacity(list.len());
            for s in list.drain(..) {
                match s {
                    Stmt::TypeDecl {
                        name,
                        type_params,
                        mut fields,
                        interface,
                        optional,
                    } if inner
                        .names
                        .get(&name)
                        .is_some_and(|n| env.names.get(&name) != Some(n)) =>
                    {
                        let fresh = inner.names[&name].clone();
                        let own = inner.under_tparams(&type_params);
                        for (_, ty) in fields.iter_mut() {
                            own.sub(ty);
                        }
                        rekey_side_tables(ast, &name, &fresh, &own);
                        if let Some(origin) = optional {
                            #[cfg(test)]
                            super::optional_members::record_lifted_members(
                                inner.values.is_tracking(),
                                origin.len(),
                            );
                            ast.optional_members.publish_type(&fresh, &origin);
                        }
                        self.hoisted.push(Stmt::TypeDecl {
                            name: fresh,
                            type_params,
                            fields,
                            interface,
                            optional: None,
                        });
                    }
                    s => kept.push(s),
                }
            }
            **list = kept;
        }
        inner
    }

    fn scope(&mut self, ast: &mut Ast, list: &mut Vec<Stmt>, env: &Env) {
        let env = self.declare(ast, &mut [&mut *list], env);
        self.list(ast, list, &env);
    }

    fn list(&mut self, ast: &mut Ast, list: &mut [Stmt], env: &Env) {
        for s in list.iter_mut() {
            self.stmt(ast, s, env);
        }
    }
}

/// Whether a declaration's fields name a type parameter of an
/// enclosing declaration (its own parameters excepted).
fn names_enclosing_tparam(fields: &[(super::PropKey, String)], own: &[String], env: &Env) -> bool {
    !env.tparams.is_empty()
        && fields
            .iter()
            .any(|(_, ty)| type_words(ty).any(|w| env.is_tparam(w) && !own.iter().any(|o| o == w)))
}

/// The parser's per-declaration records follow the declaration to its
/// new name. The literal-type record exists only for a name declared
/// once, so a record under the old name is this declaration's.
fn rekey_side_tables(ast: &mut Ast, old: &str, new: &str, env: &Env) {
    if let Some(Some(mut precise)) = ast.literal_type_decls.remove(old) {
        for (_, ty) in precise.iter_mut() {
            env.sub(ty);
        }
        ast.literal_type_decls
            .insert(new.to_string(), Some(precise));
    }
}

mod env;
pub(super) mod heritage;
mod signature;
pub(crate) mod stream_names;
mod taken;
mod type_arg_defaults;
pub(crate) mod type_query;
mod waiting;
mod walk;

#[cfg(test)]
mod tests;
