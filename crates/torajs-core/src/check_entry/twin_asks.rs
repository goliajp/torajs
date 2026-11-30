//! A check that asks for a generator twin the program has not been
//! compiled with is the round's answer. The driver compiles the program
//! again with the twin, so the program that check read, whose
//! specializations write the original class the values the twin will
//! take instead, is never built: a recheck of it, or a round retyping
//! off it, asks about a program that will not exist, and what it asks
//! the driver keeps for every later round.

use crate::ast::Ast;

/// Whether `mono`'s requests hold a generator twin `ast` was not
/// compiled with. One already in `ast`'s requests, cut or barred, is
/// not new.
pub(super) fn asks_new_twin(ast: &Ast, mono: &Ast) -> bool {
    (mono.recompile_requests.iter()).any(|r| {
        ast.generator_factory_classes.contains_key(r) && !ast.recompile_requests.contains(r)
    })
}
