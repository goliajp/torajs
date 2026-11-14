//! The omitted type argument of an injected generic stream class
//! (`ReadableStream<R = any>`, `WritableStream<W = any>`): a program's
//! `r: ReadableStream` is a `ReadableStream<any>` (TS spec §3.6.1).
//!
//! The program's own generic declarations have their defaults written
//! into every reference before injection runs (`scoped_type_decls`),
//! so a class injected afterwards gets the same rewrite here, for the
//! names the program reads as the injected classes. A declaration with
//! a type parameter of the same name keeps its signatures.

use super::super::Ast;
use super::super::ann_rewrite::{self, AnnRewrite};
use super::super::scalar_alias_spell::type_word_spans;

struct FillAny<'a> {
    names: &'a [&'a str],
}

impl AnnRewrite for FillAny<'_> {
    fn skips(&self, type_params: &[String]) -> bool {
        (type_params.iter()).any(|p| self.names.contains(&p.as_str()))
    }

    fn rewrite(&self, ann: &str) -> Option<String> {
        let b = ann.as_bytes();
        let mut out: Option<String> = None;
        let mut copied = 0usize;
        for (s, e) in type_word_spans(ann) {
            if self.names.contains(&&ann[s..e]) && b.get(e) != Some(&b'<') {
                let o = out.get_or_insert_with(String::new);
                o.push_str(&ann[copied..e]);
                o.push_str("<any>");
                copied = e;
            }
        }
        out.map(|mut o| {
            o.push_str(&ann[copied..]);
            o
        })
    }
}

/// Drops the type argument list after every reference to one of
/// `names` (`ReadableStreamDefaultReader<string>` reads as the class).
struct DropArgs<'a> {
    names: &'a [&'a str],
}

impl AnnRewrite for DropArgs<'_> {
    fn skips(&self, type_params: &[String]) -> bool {
        (type_params.iter()).any(|p| self.names.contains(&p.as_str()))
    }

    fn rewrite(&self, ann: &str) -> Option<String> {
        let b = ann.as_bytes();
        let mut out: Option<String> = None;
        let mut copied = 0usize;
        for (s, e) in type_word_spans(ann) {
            if e < copied || !self.names.contains(&&ann[s..e]) || b.get(e) != Some(&b'<') {
                continue;
            }
            let mut depth = 0usize;
            let mut end = e;
            for (i, c) in b.iter().enumerate().skip(e) {
                match c {
                    b'<' => depth += 1,
                    b'>' => depth -= 1,
                    _ => {}
                }
                if depth == 0 {
                    end = i + 1;
                    break;
                }
            }
            if end == e {
                continue;
            }
            let o = out.get_or_insert_with(String::new);
            o.push_str(&ann[copied..e]);
            copied = end;
        }
        out.map(|mut o| {
            o.push_str(&ann[copied..]);
            o
        })
    }
}

/// Writes `<any>` after every bare reference to one of `names`.
pub(super) fn fill_defaults(ast: &mut Ast, names: &[&str]) {
    rewrite_all(ast, names, &FillAny { names });
}

/// Drops the type arguments of every reference to one of `names`.
pub(super) fn drop_args(ast: &mut Ast, names: &[&str]) {
    rewrite_all(ast, names, &DropArgs { names });
}

fn rewrite_all(ast: &mut Ast, names: &[&str], rw: &dyn AnnRewrite) {
    if names.is_empty() {
        return;
    }
    let mut stmts = std::mem::take(&mut ast.stmts);
    ann_rewrite::rewrite_anns(ast, &mut stmts, 0, rw);
    ast.stmts = stmts;
    let lists = (ast.call_type_args.values_mut()).chain(ast.class_parent_type_args.values_mut());
    for a in lists.flatten().chain(ast.decl_type_params.anns_mut()) {
        ann_rewrite::sub(a, rw);
    }
}

#[cfg(test)]
mod tests {
    use super::{DropArgs, FillAny};
    use crate::ast::ann_rewrite::AnnRewrite;

    #[test]
    fn only_a_bare_reference_takes_the_argument() {
        let rw = FillAny {
            names: &["ReadableStream"],
        };
        assert_eq!(
            rw.rewrite("ReadableStream").as_deref(),
            Some("ReadableStream<any>")
        );
        assert_eq!(
            rw.rewrite("ReadableStream[]").as_deref(),
            Some("ReadableStream<any>[]")
        );
        assert_eq!(rw.rewrite("ReadableStream<string>"), None);
        assert_eq!(rw.rewrite("ReadableStreamDefaultReader"), None);
        assert_eq!(rw.rewrite("__inlobj(ReadableStream:number)"), None);
    }

    #[test]
    fn the_arguments_of_a_named_class_are_dropped() {
        let rw = DropArgs {
            names: &["ReadableStreamDefaultReader"],
        };
        assert_eq!(
            rw.rewrite("ReadableStreamDefaultReader<string>").as_deref(),
            Some("ReadableStreamDefaultReader")
        );
        assert_eq!(
            rw.rewrite("ReadableStreamDefaultReader<Map<string, number>> | null")
                .as_deref(),
            Some("ReadableStreamDefaultReader | null")
        );
        assert_eq!(rw.rewrite("ReadableStreamDefaultReader"), None);
        assert_eq!(rw.rewrite("ReadableStream<string>"), None);
    }
}
