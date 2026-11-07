//! What `deno doc` reads a type off without a checker: an initializer
//! whose form alone gives its type, and a body that returns no value
//! (which returns `void`). `tr doc --lint` asks for an explicit type
//! only where neither answers, as `deno doc --lint` does.

use torajs_core::lexer::Token;

use super::scan::Src;

/// Calls whose value has a known type: `Number(x)` is a number.
const TYPED_CALLS: [&str; 6] = ["Symbol", "Number", "String", "BigInt", "Date", "RegExp"];

/// Whether the expression in tokens `a..b` has a type by its form: a
/// literal (`-1` is an operator applied to one, which is not), a
/// template, a non-empty array or object literal, a function or arrow,
/// `new C(…)`, one of [`TYPED_CALLS`], an `as` / `<T>` / `satisfies` /
/// `!` / `await` / parentheses around such a form, `++` / `--`, or a
/// conditional whose two arms both have one.
pub(super) fn infers(src: &Src, a: usize, b: usize) -> bool {
    if a >= b {
        return false;
    }
    let top = top_level(src, a, b);
    if top.iter().any(|&k| src.t(k) == "=>") {
        return true;
    }
    let first = src.t(a);
    if first == "function" || (first == "async" && src.t(a + 1) == "function") {
        return true;
    }
    if let Some(&q) = top.iter().find(|&&k| src.t(k) == "?") {
        return match colon_of(src, &top, q) {
            Some(c) => infers(src, q + 1, c) && infers(src, c + 1, b),
            None => false,
        };
    }
    if let Some(&k) = top.iter().rev().find(|&&k| src.t(k) == "as") {
        return src.t(k + 1) != "const" || infers(src, a, k);
    }
    if let Some(&k) = top.iter().rev().find(|&&k| src.t(k) == "satisfies") {
        return infers(src, a, k);
    }
    match first {
        "<" | "++" | "--" => return true,
        "await" => return infers(src, a + 1, b),
        _ => {}
    }
    if matches!(src.t(b - 1), "++" | "--") {
        return true;
    }
    if src.t(b - 1) == "!" && b - 1 > a {
        return infers(src, a, b - 1);
    }
    if b == a + 1 {
        return literal(src, a);
    }
    let whole = |open: usize| src.after_bracket(open, b) == b;
    match first {
        "(" if whole(a) => infers(src, a + 1, b - 1),
        "[" if whole(a) => (a + 1..b - 1).any(|k| src.t(k) != ","),
        "{" if whole(a) => b > a + 2,
        "new" => {
            let mut k = a + 2;
            if !is_ident(src, a + 1) {
                return false;
            }
            if src.t(k) == "<" {
                k = src.after_angle(k, b);
            }
            k == b || (src.t(k) == "(" && whole(k))
        }
        c if TYPED_CALLS.contains(&c) => src.t(a + 1) == "(" && whole(a + 1),
        _ => false,
    }
}

/// The tokens of `a..b` outside any bracket.
fn top_level(src: &Src, a: usize, b: usize) -> Vec<usize> {
    let mut out = Vec::new();
    let mut k = a;
    while k < b {
        match src.t(k) {
            "(" | "[" | "{" => k = src.after_bracket(k, b),
            _ => {
                out.push(k);
                k += 1;
            }
        }
    }
    out
}

/// The `:` that closes the conditional whose `?` is `q`.
fn colon_of(src: &Src, top: &[usize], q: usize) -> Option<usize> {
    let mut depth = 0;
    for &k in top.iter().filter(|&&k| k > q) {
        match src.t(k) {
            "?" => depth += 1,
            ":" if depth == 0 => return Some(k),
            ":" => depth -= 1,
            _ => {}
        }
    }
    None
}

fn literal(src: &Src, k: usize) -> bool {
    matches!(
        src.toks[k].token,
        Token::Number(_)
            | Token::BigInt { .. }
            | Token::String(_)
            | Token::Template { .. }
            | Token::Regex { .. }
            | Token::True
            | Token::False
            | Token::Null
    )
}

pub(super) fn is_ident(src: &Src, k: usize) -> bool {
    matches!(
        src.toks.get(k).map(|t| &t.token),
        Some(Token::Ident(_) | Token::EscapedIdent(_))
    )
}

/// Whether the body whose braces are at `open` and `close - 1` has a
/// `return` with a value of its own, outside the functions and classes
/// nested in it. A `return` followed by a line break returns nothing.
pub(super) fn returns_value(src: &Src, open: usize, close: usize) -> bool {
    let end = close.saturating_sub(1);
    let mut k = open + 1;
    while k < end {
        match src.t(k) {
            "return" => {
                let n = k + 1;
                if n < end && !matches!(src.t(n), ";" | "}") && !src.newline_before(n) {
                    return true;
                }
                k += 1;
            }
            "function" | "class" => k = past_body(src, k + 1, end),
            "=>" if src.t(k + 1) == "{" => k = src.after_bracket(k + 1, end),
            "{" if opens_method(src, k) => k = src.after_bracket(k, end),
            _ => k += 1,
        }
    }
    false
}

/// The token after the first body `{ … }` from `k` on.
fn past_body(src: &Src, mut k: usize, end: usize) -> usize {
    while k < end {
        match src.t(k) {
            "{" => return src.after_bracket(k, end),
            "(" | "[" => k = src.after_bracket(k, end),
            _ => k += 1,
        }
    }
    end
}

/// Whether the `{` at `k` opens the body of a method written in an
/// object literal (`m() { … }`): it follows a parameter list that no
/// statement keyword heads.
fn opens_method(src: &Src, k: usize) -> bool {
    if k == 0 || src.t(k - 1) != ")" {
        return false;
    }
    let mut depth = 0i32;
    let mut i = k - 1;
    loop {
        match src.t(i) {
            ")" | "]" | "}" => depth += 1,
            "(" | "[" | "{" => {
                depth -= 1;
                if depth == 0 {
                    break;
                }
            }
            _ => {}
        }
        if i == 0 {
            return false;
        }
        i -= 1;
    }
    i > 0
        && !matches!(
            src.t(i - 1),
            "if" | "while" | "for" | "switch" | "catch" | "with" | "await"
        )
}

/// Whether the declarator whose name is token `at` (its statement
/// ending before `end`) has a type without the checker: an annotation,
/// or an initializer [`infers`] reads one off. An initializer that is
/// just the name of another top-level variable takes that variable's
/// annotation or form, one step: `var_of` gives its name token and
/// statement end.
pub(super) fn var_typed(
    src: &Src,
    at: usize,
    end: usize,
    var_of: &dyn Fn(&str) -> Option<(usize, usize)>,
) -> bool {
    let Some((a, b)) = initializer(src, at, end) else {
        return src.t(at + 1) == ":";
    };
    if b == a + 1 && is_ident(src, a) && src.t(a) != src.t(at) {
        return var_of(src.t(a)).is_some_and(|(o, oe)| {
            src.t(o + 1) == ":" || initializer(src, o, oe).is_some_and(|(x, y)| infers(src, x, y))
        });
    }
    infers(src, a, b)
}

/// The initializer tokens of the declarator whose unannotated name is
/// token `at`: from past its `=` to the `,` or `;` that ends it.
fn initializer(src: &Src, at: usize, end: usize) -> Option<(usize, usize)> {
    if src.t(at + 1) != "=" {
        return None;
    }
    let a = at + 2;
    let mut k = a;
    while k < end && !matches!(src.t(k), "," | ";") {
        match src.t(k) {
            "(" | "[" | "{" => k = src.after_bracket(k, end),
            // type arguments, as in `new Map<string, number>()`
            "<" if is_ident(src, k - 1) && src.t(src.after_angle(k, end)) == "(" => {
                k = src.after_angle(k, end)
            }
            _ => k += 1,
        }
    }
    Some((a, k))
}
