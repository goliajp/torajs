//! The `__`-prefixed identifier spellings the PROGRAM TEXT contains.
//!
//! Three checker sites — the undeclared read
//! ([`crate::check_type_of_ident`]), the undeclared write
//! ([`crate::check_assign_ident`]) and the unresolved capture
//! ([`crate::check_type_of_fn`]) — give an unresolvable name the
//! §6.2.5.5 / §6.2.5.6 posture (types `Any`, one deduped warning, a
//! catchable `ReferenceError` when evaluated) rather than a compile
//! reject. Each kept one carve-out that stayed a hard error: a
//! `__`-prefixed name, on the reasoning that the compiler synthesizes
//! those, so an unresolved one is a compiler bug rather than user code.
//!
//! The reasoning is right; `__` cannot carry it. The prefix is tr's
//! own minting convention, not a reserved namespace, and sputnik's
//! half of test262 writes `__ref`, `__func`, `__key`, `__in__while` as
//! ordinary user identifiers throughout.
//!
//! Provenance carries it, and the boundary is the LEXER, not the
//! arena: an identifier the program wrote arrived as a `Token::Ident`.
//! Reading the expression arena instead would be wrong, because the
//! parser mints too — binary `in` becomes a synthetic
//! `__torajs_in_op(key, obj)` call at parse time
//! (`parser::expr_prec`), and `#x` becomes `__priv_<class>__<x>`.
//! Both are Ident NODES that were never Ident TOKENS, and calling
//! them user code cost 80 conformance cases when this pass first read
//! the arena.
//!
//! Filled from every token stream that feeds the shared Ast — the
//! whole program, each imported module, each direct `eval` source
//! ([`crate::parser::entry`]) and each template interpolation
//! ([`crate::parser::expr_entry`]) — so a `__` user name is recognised
//! wherever it was written.
//!
//! Only `__`-prefixed spellings are kept: the judge asks about no
//! others, and a full ident set would be a per-program allocation for
//! nothing. Recording in the parser rather than as a prelude pass also
//! means the reduced pipelines get it for free — the REPL and the LSP
//! skip most of the desugar chain but they all parse through here.
//!
//! The same scan fills [`ProgramCensus`], the features whose absence
//! lets a whole-tree pass return at once.

use super::Ast;
use crate::lexer::{Spanned, TemplatePart, Token};

pub fn record_source_spellings(ast: &mut Ast, tokens: &[Spanned]) {
    for (i, t) in tokens.iter().enumerate() {
        match &t.token {
            Token::Ident(n) => {
                ast.census.note(n);
                if n.starts_with("__") && !ast.source_dunder_idents.contains(n) {
                    ast.source_dunder_idents.insert(n.clone());
                }
                if n == "constructor"
                    && i > 0
                    && matches!(tokens[i - 1].token, Token::Dot | Token::QuestionDot)
                {
                    ast.census.constructor_key = true;
                }
            }
            Token::String(s) if *s == "constructor" => ast.census.constructor_key = true,
            Token::Template { parts } => {
                let key = |p: &TemplatePart| matches!(p, TemplatePart::Lit { cooked, .. } if *cooked == "constructor");
                ast.census.constructor_key |= parts.iter().any(key);
            }
            _ => {}
        }
    }
}

/// What the program spells, for the passes that have nothing to do
/// without it and can return before walking the tree. Read from the
/// same token streams as the `__` spellings above, so an imported
/// module, an eval text, an injected helper's source and a template
/// interpolation all count; a pass that mints such a node itself sets
/// the bit where it mints (`Ast::arguments_ident`), and one that mints
/// an identifier from a name it was handed passes the name to
/// [`ProgramCensus::note`].
#[derive(PartialEq, Debug, Clone, Copy, Default)]
pub(crate) struct ProgramCensus {
    /// The current program completed a closed static module walk.
    pub(crate) closed_console_modules: bool,
    /// An `arguments` identifier may be in the arena: spelled by a
    /// token stream (§10.4.4 makes the object observable only through
    /// that name) or minted by a pass.
    pub(crate) arguments: bool,
    /// An `eval`, `Function` or `__t262_evalScript` identifier may be
    /// in the arena: the names every rewrite of `desugar_eval` keys on
    /// (§19.2.1 direct and indirect eval, §20.2.1.1 the Function
    /// constructor, the test262 host's `$262.evalScript`).
    pub(crate) eval: bool,
    /// A `process` identifier may be in the arena, under the name the
    /// program reads or the one the `node:process` module source spells
    /// (`modules::load_builtin::is_process`).
    pub(crate) process: bool,
    /// Some declaration binds a builtin global's name: set by the
    /// parser where it reads a binding (`Ast::note_bound_name`); library,
    /// eval and helper sources parse into the same Ast, so theirs count
    /// too. False lets `rename_builtin_shadows` skip the program without
    /// a walk.
    pub(crate) binds_builtin_name: bool,
    /// A `constructor` property may be read by a key the program
    /// spells: a member name after `.` or `?.`, or a string or
    /// template literal that could be a computed key
    /// ([`super::dynamic_code::constructor_reaches_code`]).
    pub(crate) constructor_key: bool,
}

impl ProgramCensus {
    /// Record an identifier spelled `name`.
    pub(crate) fn note(&mut self, name: &str) {
        match name {
            "arguments" => self.arguments = true,
            n if super::dynamic_code::names_code_global(n) || n == "__t262_evalScript" => {
                self.eval = true
            }
            // the two spellings `load_builtin::is_process` answers
            "process" | crate::modules::load_builtin::RESERVED_PROCESS => self.process = true,
            _ => {}
        }
    }
}

impl Ast {
    /// A fresh `arguments` read. Every pass that mints one goes
    /// through here, so `census.arguments` stays a sound "no such read
    /// anywhere" when it is false.
    pub(crate) fn arguments_ident(&mut self) -> super::ExprId {
        self.census.arguments = true;
        self.add_expr(super::Expr::Ident("arguments".into()))
    }
}

/// Is this name one TR minted, rather than one the program spelled?
///
/// The one judge behind every site that used to ask
/// `name.starts_with("__")`: the three undeclared-name checker sites
/// (through `Checker::is_synthesized_dunder`, which reads its own
/// copy of the set) and the lowering's data-global promote gate.
pub fn is_synthesized_dunder(ast: &Ast, name: &str) -> bool {
    name.starts_with("__") && !ast.source_dunder_idents.contains(name)
}

/// Is this a binding the program declared: a name it spelled, or the
/// `__m<k>_<name>` the module resolver gives a module's own top-level
/// binding `<name>` that would collide or that nothing imports?
pub(crate) fn is_program_binding(ast: &Ast, name: &str) -> bool {
    !is_synthesized_dunder(ast, name)
        || name.strip_prefix("__m").is_some_and(|rest| {
            let digits = rest.bytes().take_while(u8::is_ascii_digit).count();
            digits > 0
                && rest[digits..]
                    .strip_prefix('_')
                    .is_some_and(|own| !own.is_empty() && is_program_binding(ast, own))
        })
}

#[cfg(test)]
mod tests {
    /// The census's `process` spellings are the ones `inject_process`
    /// counts, so its early return skips no program that pass reads.
    #[test]
    fn the_process_bit_answers_what_inject_process_counts() {
        use crate::modules::load_builtin::{RESERVED_FS, RESERVED_PROCESS, is_process};
        for name in [
            "process",
            RESERVED_PROCESS,
            RESERVED_FS,
            "fs",
            "os",
            "Process",
        ] {
            let mut census = super::ProgramCensus::default();
            census.note(name);
            assert_eq!(census.process, is_process(name), "{name}");
        }
    }

    /// `census.arguments` is only sound while every minted `arguments`
    /// read goes through `Ast::arguments_ident`; a pass that built the
    /// node by hand would let `desugar_arguments_object` skip a program
    /// that has one.
    #[test]
    fn every_minted_arguments_read_sets_the_census() {
        fn walk(dir: &std::path::Path, hits: &mut Vec<String>) {
            for entry in std::fs::read_dir(dir).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    walk(&path, hits);
                } else if path.extension().is_some_and(|e| e == "rs")
                    && !path.ends_with("ast/source_dunder_idents.rs")
                {
                    let text = std::fs::read_to_string(&path).unwrap();
                    for (i, line) in text.lines().enumerate() {
                        let code = line.trim_start();
                        if !code.starts_with("//") && code.contains("Ident(\"arguments\"") {
                            hits.push(format!("{}:{}", path.display(), i + 1));
                        }
                    }
                }
            }
        }
        let mut hits = Vec::new();
        let src = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        walk(&src, &mut hits);
        assert!(
            hits.is_empty(),
            "mint through Ast::arguments_ident: {hits:?}"
        );
    }
}
