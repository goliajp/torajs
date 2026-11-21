//! The omitted type arguments of an injected generic stream class
//! (`ReadableStream<R = any>`, `WritableStream<W = any>`,
//! `TransformStream<I = any, O = any>`): a program's `r: ReadableStream`
//! is a `ReadableStream<any>`, and its `t: TransformStream<string>` a
//! `TransformStream<string, any>` (TS spec §3.6.1).
//!
//! The program's own generic declarations have their defaults written
//! into every reference before injection runs (`scoped_type_decls`),
//! so a class injected afterwards gets the same rewrite here, for the
//! names the program reads as the injected classes. A declaration with
//! a type parameter of the same name keeps its signatures.

use super::super::ann_rewrite::{self, AnnRewrite};
use super::super::scalar_alias_spell::type_word_spans;
use super::super::{Ast, Expr};
use crate::ast::type_ann::kw;
use crate::ast::type_ann::scan::split_top_pipe;

/// Each name with the number of type parameters its class declares,
/// every one defaulting to `any`.
struct FillAny<'a> {
    names: &'a [(&'a str, usize)],
}

impl FillAny<'_> {
    fn arity(&self, name: &str) -> Option<usize> {
        (self.names.iter()).find_map(|&(n, k)| (n == name).then_some(k))
    }
}

/// The index of the `>` closing the type argument list that opens at
/// `ann[open]`, and how many arguments it holds. The arguments of an
/// annotation are spelled `Name<A|B>`; a function type's `->` closes
/// nothing.
fn arg_list(ann: &str, open: usize) -> Option<(usize, usize)> {
    let mut depth = 0usize;
    let mut prev = 0u8;
    for (i, c) in ann.bytes().enumerate().skip(open) {
        match c {
            b'<' => depth += 1,
            b'>' if prev != b'-' => {
                depth -= 1;
                if depth == 0 {
                    return Some((i, split_top_pipe(&ann[open + 1..i]).len()));
                }
            }
            _ => {}
        }
        prev = c;
    }
    None
}

impl AnnRewrite for FillAny<'_> {
    fn skips(&self, type_params: &[String]) -> bool {
        (type_params.iter()).any(|p| self.arity(p).is_some())
    }

    fn rewrite(&self, ann: &str) -> Option<String> {
        // where each omitted list goes: a reference inside another
        // one's argument list fills before that list's own close
        let mut at_fill: Vec<(usize, String)> = Vec::new();
        for (s, e) in type_word_spans(ann) {
            let Some(k) = self.arity(&ann[s..e]) else {
                continue;
            };
            let (at, given) = match ann.as_bytes().get(e) {
                Some(&b'<') => match arg_list(ann, e) {
                    Some(list) => list,
                    None => continue,
                },
                _ => (e, 0),
            };
            if given >= k {
                continue;
            }
            let fill = vec![kw::ANY; k - given].join("|");
            at_fill.push(match given {
                0 => (at, format!("<{fill}>")),
                _ => (at, format!("|{fill}")),
            });
        }
        if at_fill.is_empty() {
            return None;
        }
        at_fill.sort_by_key(|&(at, _)| at);
        let mut out = String::with_capacity(ann.len() + 8 * at_fill.len());
        let mut copied = 0usize;
        for (at, fill) in &at_fill {
            out.push_str(&ann[copied..*at]);
            out.push_str(fill);
            copied = *at;
        }
        out.push_str(&ann[copied..]);
        Some(out)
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

/// Completes every reference to one of `names` to as many type
/// arguments as its class declares, `any` for each one omitted; so too
/// the type arguments written on a `new` of the class.
pub(super) fn fill_defaults(ast: &mut Ast, names: &[(&str, usize)]) {
    if names.is_empty() {
        return;
    }
    let rw = FillAny { names };
    let plain: Vec<&str> = names.iter().map(|&(n, _)| n).collect();
    rewrite_all(ast, &plain, &rw);
    for (id, args) in ast.call_type_args.iter_mut() {
        let k = match ast.exprs.get(id.0 as usize) {
            Some(Expr::New { class_name, .. }) => rw.arity(class_name),
            _ => None,
        };
        if let Some(k) = k.filter(|&k| !args.is_empty() && args.len() < k) {
            args.resize(k, kw::any());
        }
    }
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
            names: &[("ReadableStream", 1)],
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
    fn a_two_parameter_class_takes_every_omitted_argument() {
        let rw = FillAny {
            names: &[("TransformStream", 2), ("ReadableStream", 1)],
        };
        let cases = [
            ("TransformStream", Some("TransformStream<any|any>")),
            (
                "TransformStream<string>",
                Some("TransformStream<string|any>"),
            ),
            ("TransformStream<string|number>", None),
            (
                "TransformStream<Map<string|number>>",
                Some("TransformStream<Map<string|number>|any>"),
            ),
            (
                "TransformStream<__fn(string)->(void)>",
                Some("TransformStream<__fn(string)->(void)|any>"),
            ),
            (
                "TransformStream[]|null",
                Some("TransformStream<any|any>[]|null"),
            ),
            (
                "Promise<TransformStream<number>>",
                Some("Promise<TransformStream<number|any>>"),
            ),
            (
                "TransformStream<ReadableStream|TransformStream>",
                Some("TransformStream<ReadableStream<any>|TransformStream<any|any>>"),
            ),
            ("TransformStreamDefaultController", None),
        ];
        for (ann, want) in cases {
            assert_eq!(rw.rewrite(ann).as_deref(), want, "{ann}");
        }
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
