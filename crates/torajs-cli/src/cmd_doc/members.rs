//! The members of a class, interface or enum body, read off its tokens.

use std::collections::HashSet;

use super::model::Member;
use super::scan::Src;

/// Words that end a member when they close a line: the member goes on
/// past a line break after any of these.
const CONTINUES_AFTER: [&str; 10] = ["=", ",", ":", "|", "&", "?", "=>", "(", ".", "+"];
/// Tokens that, opening a line, carry on the member above.
const CONTINUES_WITH: [&str; 8] = ["|", "&", ".", "=>", "=", "?", ":", "{"];

const MODIFIERS: [&str; 12] = [
    "public",
    "private",
    "protected",
    "static",
    "abstract",
    "readonly",
    "declare",
    "override",
    "async",
    "accessor",
    "get",
    "set",
];

/// The members of the body whose braces sit at `open` and `close`.
pub(super) fn members(src: &Src, kind: &str, open: usize, close: usize) -> Vec<Member> {
    let mut out = Vec::new();
    let mut prev_end = src.toks.get(open).map_or(0, |t| t.span.end);
    // (name, static) of the bodiless method signatures seen so far: the
    // implementation after a class's overload signatures is not visible
    let mut overloaded: HashSet<(String, bool)> = HashSet::new();
    for (a, b) in split(src, open + 1, close) {
        let doc = src.doc_before(prev_end, src.toks[a].span.start);
        prev_end = src.toks[b - 1].span.end;
        let m = if kind == "enum" {
            Some(Member {
                kind: "enumMember",
                name: src.t(a).to_string(),
                signature: src.slice(a, b),
                visibility: "public",
                ..Member::default()
            })
        } else {
            member(src, a, b).and_then(|(m, has_body)| {
                if kind != "class" || !matches!(m.kind, "method" | "constructor") {
                    return Some(m);
                }
                let key = (m.name.clone(), m.is_static);
                if !has_body {
                    overloaded.insert(key);
                    Some(m)
                } else if overloaded.remove(&key) {
                    None
                } else {
                    Some(m)
                }
            })
        };
        if let Some(mut m) = m {
            m.doc = doc;
            out.push(m);
        }
    }
    out
}

/// Splits a body's tokens into one range per member.
fn split(src: &Src, from: usize, end: usize) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    let mut start = from;
    let mut in_init = false;
    let mut k = from;
    while k < end {
        if k > start
            && src.newline_before(k)
            && !CONTINUES_AFTER.contains(&src.t(k - 1))
            && !CONTINUES_WITH.contains(&src.t(k))
        {
            push(&mut out, start, k);
            start = k;
            in_init = false;
        }
        match src.t(k) {
            ";" | "," => {
                push(&mut out, start, k);
                k += 1;
                start = k;
                in_init = false;
            }
            "{" => {
                k = src.after_bracket(k, end);
                push(&mut out, start, k);
                start = k;
                in_init = false;
            }
            "(" | "[" => k = src.after_bracket(k, end),
            "=" => {
                in_init = true;
                k += 1;
            }
            ":" if !in_init => {
                let brace_stops = k > 0 && src.t(k - 1) == ")";
                k = src.type_end(k + 1, end, brace_stops);
            }
            _ => k += 1,
        }
    }
    push(&mut out, start, end);
    out
}

/// One class or interface member in `a..b`, and whether a body follows
/// its signature; `None` for a static block or an ES private (`#x`)
/// member, which no caller can reach.
fn member(src: &Src, a: usize, b: usize) -> Option<(Member, bool)> {
    let mut m = Member {
        visibility: "public",
        ..Member::default()
    };
    let mut accessor = None;
    let mut k = a;
    while k + 1 < b
        && MODIFIERS.contains(&src.t(k))
        && !matches!(src.t(k + 1), "(" | ":" | "?" | "=" | "<" | "!" | ";" | ",")
    {
        match src.t(k) {
            "private" => m.visibility = "private",
            "protected" => m.visibility = "protected",
            "static" => m.is_static = true,
            "abstract" => m.is_abstract = true,
            "get" => accessor = Some("getter"),
            "set" => accessor = Some("setter"),
            _ => {}
        }
        k += 1;
    }
    let generator = src.t(k) == "*";
    if generator {
        k += 1;
    }
    if src.t(k) == "{" || src.t(k).starts_with('#') {
        return None;
    }
    let name_end = match src.t(k) {
        "[" => src.after_bracket(k, b),
        "(" | "<" => k,
        "new" if matches!(src.t(k + 1), "(" | "<") => k + 1,
        _ => k + 1,
    };
    m.name = src.slice(k, name_end);
    let mut n = name_end;
    if matches!(src.t(n), "?" | "!") {
        m.optional = src.t(n) == "?";
        n += 1;
    }
    let sig_end = if matches!(src.t(n), "(" | "<") {
        m.kind = match (accessor, m.name.as_str()) {
            (Some(kind), _) => kind,
            (None, "constructor") => "constructor",
            (None, "") => "callSignature",
            (None, "new") => "constructSignature",
            _ => "method",
        };
        let open = if src.t(n) == "<" {
            src.after_angle(n, b)
        } else {
            n
        };
        let after = src.after_bracket(open, b);
        m.params = src.split_commas(open + 1, after - 1).len();
        let (written, sig_end) = super::model::return_type(src, after, b);
        m.has_type = written.is_some() || super::model::void_body(src, sig_end, b, generator);
        sig_end
    } else {
        m.kind = if src.t(k) == "[" && src.t(n) == ":" && m.name.contains(':') {
            "indexSignature"
        } else {
            "property"
        };
        m.has_type = match src.t(n) {
            ":" => true,
            "=" => super::simple::infers(src, n + 1, init_end(src, n + 1, b)),
            _ => false,
        };
        if src.t(n) == ":" {
            src.type_end(n + 1, b, false)
        } else {
            n
        }
    };
    m.signature = src.slice(a, sig_end);
    m.toks = (a, sig_end);
    Some((m, sig_end < b && src.t(sig_end) == "{"))
}

/// The end of a field initializer starting at `a`: its member's end,
/// before the `;` that may close it.
fn init_end(src: &Src, a: usize, b: usize) -> usize {
    let mut e = b;
    while e > a && src.t(e - 1) == ";" {
        e -= 1;
    }
    e
}

fn push(out: &mut Vec<(usize, usize)>, a: usize, b: usize) {
    if a < b {
        out.push((a, b));
    }
}
