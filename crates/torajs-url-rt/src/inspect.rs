//! What `console.log` prints for a `URL`: the object Node's
//! `URL.prototype[inspect.custom]` builds (every attribute, `searchParams`
//! as a `URLSearchParams` over the query's name-value pairs) laid out
//! the way `util.inspect` lays it out at the top level. The text is the
//! same wherever the URL is printed: it is inserted as it is, never
//! indented again for the value around it.

use torajs_url::{ParseError, Url, form};

use crate::{Part, part};

/// The attributes printed before `searchParams`, in order.
const LEADING: [(&str, Option<Part>); 10] = [
    ("href", None),
    ("origin", Some(Part::Origin)),
    ("protocol", Some(Part::Protocol)),
    ("username", Some(Part::Username)),
    ("password", Some(Part::Password)),
    ("host", Some(Part::Host)),
    ("hostname", Some(Part::Hostname)),
    ("port", Some(Part::Port)),
    ("pathname", Some(Part::Pathname)),
    ("search", Some(Part::Search)),
];

/// `util.inspect`'s `breakLength`: a `URLSearchParams` whose entries
/// are longer than this together goes one entry to a line.
const BREAK_LENGTH: usize = 80;

/// The printed form of the URL whose href is `href`;
/// [`ParseError::IdnaUnsupported`] when its origin depends on a domain
/// that needs UTS #46 processing, as the `origin` getter reports.
pub fn inspect(href: &str) -> Result<String, ParseError> {
    let mut out = String::from("URL {\n");
    for (name, which) in LEADING {
        let value = match which {
            None => href.to_string(),
            Some(p) => part(href, p)?,
        };
        row(&mut out, name, &quoted(&value));
        out.push_str(",\n");
    }
    row(&mut out, "searchParams", &search_params(href));
    out.push_str(",\n");
    row(&mut out, "hash", &quoted(&part(href, Part::Hash)?));
    out.push_str("\n}");
    Ok(out)
}

fn row(out: &mut String, name: &str, value: &str) {
    out.push_str("  ");
    out.push_str(name);
    out.push_str(": ");
    out.push_str(value);
}

/// The `URLSearchParams` of the URL's query, as Node's
/// `URLSearchParams.prototype[inspect.custom]` prints it one level in.
fn search_params(href: &str) -> String {
    let query = Url::parse(href, None)
        .ok()
        .and_then(|u| u.query().map(|q| form::parse(q.as_bytes())))
        .unwrap_or_default();
    if query.is_empty() {
        return "URLSearchParams {}".to_string();
    }
    let entries: Vec<String> = query
        .iter()
        .map(|(n, v)| {
            let mut e = quoted(n);
            e.push_str(" => ");
            e.push_str(&quoted(v));
            e
        })
        .collect();
    let units: usize = entries.iter().map(|e| e.encode_utf16().count()).sum();
    // past the line length, Node's two-space indentation, indented again
    // by the two the `searchParams` row sits at
    let (open, separator) = if units + 2 * (entries.len() - 1) > BREAK_LENGTH {
        ("URLSearchParams {\n    ", ",\n    ")
    } else {
        ("URLSearchParams { ", ", ")
    };
    let mut out = String::from(open);
    out.push_str(&entries.join(separator));
    out.push_str(" }");
    out
}

/// `s` as `util.inspect` quotes a string: in single quotes, or in
/// double quotes when it holds a single quote and no double quote, or
/// in backquotes when it holds both and no backquote or `${`; the
/// quote in use, the backslash and the C0 / C1 controls escaped.
fn quoted(s: &str) -> String {
    let quote = if !s.contains('\'') {
        '\''
    } else if !s.contains('"') {
        '"'
    } else if !s.contains('`') && !s.contains("${") {
        '`'
    } else {
        '\''
    };
    let mut out = String::with_capacity(s.len() + 2);
    out.push(quote);
    for c in s.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '\u{8}' => out.push_str("\\b"),
            '\t' => out.push_str("\\t"),
            '\n' => out.push_str("\\n"),
            '\u{c}' => out.push_str("\\f"),
            '\r' => out.push_str("\\r"),
            c if c == quote => {
                out.push('\\');
                out.push(c);
            }
            c if (c as u32) < 0x20 || (0x7f..0xa0).contains(&(c as u32)) => {
                const HEX: &[u8; 16] = b"0123456789ABCDEF";
                out.push_str("\\x");
                out.push(HEX[(c as usize) >> 4] as char);
                out.push(HEX[(c as usize) & 0xf] as char);
            }
            c => out.push(c),
        }
    }
    out.push(quote);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_url_prints_every_attribute() {
        let want = "URL {\n  href: 'https://a/b',\n  origin: 'https://a',\n  \
                    protocol: 'https:',\n  username: '',\n  password: '',\n  \
                    host: 'a',\n  hostname: 'a',\n  port: '',\n  pathname: '/b',\n  \
                    search: '',\n  searchParams: URLSearchParams {},\n  hash: ''\n}";
        assert_eq!(inspect("https://a/b").unwrap(), want);
        assert_eq!(
            inspect("blob:https://\u{fc}.com/").unwrap_err(),
            ParseError::IdnaUnsupported
        );
    }

    #[test]
    fn search_params_break_past_the_line_length() {
        let short = search_params("https://a/?q=1&r=a+b&e");
        assert_eq!(
            short,
            "URLSearchParams { 'q' => '1', 'r' => 'a b', 'e' => '' }"
        );
        let long = search_params("https://a/b?x=1&y=a+b&z&=e&q=%41%zz&k=%27q%22&k2=it%27s");
        let want = "URLSearchParams {\n    'x' => '1',\n    'y' => 'a b',\n    \
                    'z' => '',\n    '' => 'e',\n    'q' => 'A%zz',\n    \
                    'k' => `'q\"`,\n    'k2' => \"it's\" }";
        assert_eq!(long, want);
    }

    #[test]
    fn strings_are_quoted_as_inspect_quotes_them() {
        assert_eq!(quoted("a"), "'a'");
        assert_eq!(quoted("it's"), "\"it's\"");
        assert_eq!(quoted("'\""), "`'\"`");
        assert_eq!(quoted("'\"`"), "'\\'\"`'");
        assert_eq!(quoted("\n\t\\\u{1}\u{7f}é"), "'\\n\\t\\\\\\x01\\x7Fé'");
    }
}
