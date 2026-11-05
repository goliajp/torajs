//! What the kernels compute, on Rust strings: the C entries in the
//! crate root only convert string cells in and out.

use torajs_url::{Origin, ParseError, Url};

/// The outcome of the URL constructor's parse.
#[derive(Debug, PartialEq, Eq)]
pub enum Parsed {
    /// The href of the parsed URL.
    Href(String),
    /// The input, or the base, is not a URL.
    Invalid,
    /// Whether the input (or the base) is a URL depends on a domain
    /// that needs UTS #46 processing.
    Undecided,
}

/// `new URL(input, base)`: the base is parsed on its own first, and
/// the input against it.
pub fn parse(input: &str, base: Option<&str>) -> Parsed {
    let base = match base.map(|b| Url::parse(b, None)) {
        None => None,
        Some(Ok(url)) => Some(url),
        Some(Err(e)) => return failed(e),
    };
    match Url::parse(input, base.as_ref()) {
        Ok(url) => Parsed::Href(url.into_string()),
        Err(e) => failed(e),
    }
}

fn failed(e: ParseError) -> Parsed {
    if e == ParseError::IdnaUnsupported {
        Parsed::Undecided
    } else {
        Parsed::Invalid
    }
}

/// A component the `URL` interface has a getter for, besides `href`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Protocol,
    Username,
    Password,
    Host,
    Hostname,
    Port,
    Pathname,
    Search,
    Hash,
    Origin,
}

impl Part {
    /// The component the injected class asks for by `index`, in the
    /// order of the variants.
    pub fn from_index(index: i64) -> Option<Part> {
        use Part::*;
        Some(match index {
            0 => Protocol,
            1 => Username,
            2 => Password,
            3 => Host,
            4 => Hostname,
            5 => Port,
            6 => Pathname,
            7 => Search,
            8 => Hash,
            9 => Origin,
            _ => return None,
        })
    }
}

/// The component `which` of the URL whose href is `href`;
/// [`ParseError::IdnaUnsupported`] when the origin of a `blob` URL
/// depends on a domain that needs UTS #46 processing.
///
/// `href` is a serialization the parser produced, which parses back to
/// the same URL; an `href` that does not parse (never the case) answers
/// `""`.
pub fn part(href: &str, which: Part) -> Result<String, ParseError> {
    let parsed = Url::parse(href, None);
    debug_assert!(
        parsed.is_ok(),
        "an href the parser produced reparses: {href}"
    );
    let Ok(url) = parsed else {
        return Ok(String::new());
    };
    let text = match which {
        Part::Protocol => url.protocol(),
        Part::Username => url.username(),
        Part::Password => url.password(),
        Part::Host => url.host(),
        Part::Hostname => url.hostname(),
        Part::Port => url.port(),
        Part::Pathname => url.pathname(),
        Part::Search => url.search(),
        Part::Hash => url.hash(),
        Part::Origin => {
            return match url.origin() {
                Ok(Origin::Tuple(s)) => Ok(s),
                Ok(Origin::Opaque) => Ok("null".into()),
                Err(e) => Err(e),
            };
        }
    };
    Ok(text.into())
}

/// Replace every surrogate code point of the WTF-8 `bytes` with
/// U+FFFD, which leaves UTF-8 of the same length: both are three bytes.
pub fn usv_in_place(bytes: &mut [u8]) {
    let mut at = 0;
    while at + 2 < bytes.len() {
        // a surrogate is ED A0..=BF xx; every other ED lead has 80..=9F
        if bytes[at] == 0xED && bytes[at + 1] >= 0xA0 {
            bytes[at..at + 3].copy_from_slice("\u{FFFD}".as_bytes());
            at += 3;
        } else {
            at += 1;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_resolves_against_a_base() {
        let p = parse("../c?x#y", Some("https://u:p@example.com:8080/a/b"));
        assert_eq!(p, Parsed::Href("https://u:p@example.com:8080/c?x#y".into()));
        assert_eq!(parse("/x", None), Parsed::Invalid);
        assert_eq!(parse("x", Some("not a url")), Parsed::Invalid);
        assert_eq!(parse("https://ü.com/", None), Parsed::Undecided);
        assert_eq!(parse("/x", Some("https://ü.com/")), Parsed::Undecided);
    }

    #[test]
    fn every_part_reads_its_component() {
        let href = "https://u:p@example.com:8080/c?x#y";
        let want = [
            "https:",
            "u",
            "p",
            "example.com:8080",
            "example.com",
            "8080",
            "/c",
            "?x",
            "#y",
            "https://example.com:8080",
        ];
        for (i, w) in want.iter().enumerate() {
            let p = Part::from_index(i as i64).unwrap();
            assert_eq!(part(href, p).unwrap(), *w, "{p:?}");
        }
        assert_eq!(Part::from_index(10), None);
        assert_eq!(part("data:x", Part::Origin).unwrap(), "null");
        assert_eq!(
            part("blob:https://ü.com/", Part::Origin),
            Err(ParseError::IdnaUnsupported)
        );
    }

    #[test]
    fn lone_surrogates_become_replacement_characters() {
        // "a", lone U+D800, "b", U+D7FF (an ED lead that is no surrogate)
        let mut b = vec![b'a', 0xED, 0xA0, 0x80, b'b', 0xED, 0x9F, 0xBF];
        usv_in_place(&mut b);
        assert_eq!(std::str::from_utf8(&b).unwrap(), "a\u{FFFD}b\u{D7FF}");
    }
}
