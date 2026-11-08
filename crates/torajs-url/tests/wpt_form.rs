//! `application/x-www-form-urlencoded` cases from the web-platform-tests
//! (`url/urlencoded-parser.any.js` and `url/urlsearchparams-stringifier.any.js`,
//! 3-Clause BSD License, see `data/LICENSE-WPT.md`), transcribed from
//! their scripts: the parser's input and expected name-value pairs, and
//! the serializations a `URLSearchParams` built from them must give.

use torajs_url::form;

/// (input, expected pairs) of `urlencoded-parser.any.js`.
const PARSED: &[(&str, &[(&str, &str)])] = &[
    ("test", &[("test", "")]),
    ("\u{FEFF}test=\u{FEFF}", &[("\u{FEFF}test", "\u{FEFF}")]),
    ("%EF%BB%BFtest=%EF%BB%BF", &[("\u{FEFF}test", "\u{FEFF}")]),
    ("%EF%BF%BF=%EF%BF%BF", &[("\u{FFFF}", "\u{FFFF}")]),
    ("%FE%FF", &[("\u{FFFD}\u{FFFD}", "")]),
    ("%FF%FE", &[("\u{FFFD}\u{FFFD}", "")]),
    ("†&†=x", &[("†", ""), ("†", "x")]),
    ("%C2", &[("\u{FFFD}", "")]),
    ("%C2x", &[("\u{FFFD}x", "")]),
    (
        "_charset_=windows-1252&test=%C2x",
        &[("_charset_", "windows-1252"), ("test", "\u{FFFD}x")],
    ),
    ("", &[]),
    ("a", &[("a", "")]),
    ("a=b", &[("a", "b")]),
    ("a=", &[("a", "")]),
    ("=b", &[("", "b")]),
    ("&", &[]),
    ("&a", &[("a", "")]),
    ("a&", &[("a", "")]),
    ("a&a", &[("a", ""), ("a", "")]),
    ("a&b&c", &[("a", ""), ("b", ""), ("c", "")]),
    ("a=b&c=d", &[("a", "b"), ("c", "d")]),
    ("a=b&c=d&", &[("a", "b"), ("c", "d")]),
    ("&&&a=b&&&&c=d&", &[("a", "b"), ("c", "d")]),
    ("a=a&a=b&a=c", &[("a", "a"), ("a", "b"), ("a", "c")]),
    ("a==a", &[("a", "=a")]),
    ("a=a+b+c+d", &[("a", "a b c d")]),
    ("%=a", &[("%", "a")]),
    ("%a=a", &[("%a", "a")]),
    ("%a_=a", &[("%a_", "a")]),
    ("%61=a", &[("a", "a")]),
    ("%61+%4d%4D=", &[("a MM", "")]),
    ("id=0&value=%", &[("id", "0"), ("value", "%")]),
    ("b=%2sf%2a", &[("b", "%2sf*")]),
    ("b=%2%2af%2a", &[("b", "%2*f*")]),
    ("b=%%2a", &[("b", "%*")]),
];

#[test]
fn urlencoded_parser() {
    let mut failed = Vec::new();
    for &(input, want) in PARSED {
        let got = form::parse(input.as_bytes());
        let got: Vec<(&str, &str)> = got.iter().map(|(n, v)| (n.as_str(), v.as_str())).collect();
        if got != want {
            failed.push(format!("{input:?}: got {got:?}, want {want:?}"));
        }
    }
    println!(
        "urlencoded-parser: {} pass, 0 skip, {} fail",
        PARSED.len() - failed.len(),
        failed.len()
    );
    assert_eq!(PARSED.len(), 35);
    assert!(failed.is_empty(), "{failed:#?}");
}

/// (pairs appended one by one, the serialization after the last) of the
/// stringifier tests that build their list with `append`.
const SERIALIZED: &[(&[(&str, &str)], &str)] = &[
    (&[("a", "b c")], "a=b+c"),
    (&[("a b", "c")], "a+b=c"),
    (
        &[("a", ""), ("a", ""), ("", "b"), ("", ""), ("", "")],
        "a=&a=&=b&=&=",
    ),
    (&[("", "b"), ("", "b")], "=b&=b"),
    (&[("", ""), ("", "")], "=&="),
    (&[("a", "b+c")], "a=b%2Bc"),
    (&[("a+b", "c")], "a%2Bb=c"),
    (&[("=", "a"), ("b", "=")], "%3D=a&b=%3D"),
    (&[("&", "a"), ("b", "&")], "%26=a&b=%26"),
    (&[("a", "*-._")], "a=*-._"),
    (&[("*-._", "c")], "*-._=c"),
    (&[("a", "b%c")], "a=b%25c"),
    (&[("a%b", "c")], "a%25b=c"),
    (&[("a", "b\0c")], "a=b%00c"),
    (&[("a\0b", "c")], "a%00b=c"),
    (&[("a", "b\u{1F4A9}c")], "a=b%F0%9F%92%A9c"),
    (&[("a\u{1F4A9}b", "c")], "a%F0%9F%92%A9b=c"),
    (
        &[("a\nb", "c\rd"), ("e\n\rf", "g\r\nh")],
        "a%0Ab=c%0Dd&e%0A%0Df=g%0D%0Ah",
    ),
];

/// (constructor input, `toString()`) of the stringifier's round trips.
const ROUND_TRIPS: &[(&str, &str)] = &[
    ("a=b&c=d&&e&&", "a=b&c=d&e="),
    ("a = b &a=b&c=d%20", "a+=+b+&a=b&c=d+"),
    ("a=&a=b", "a=&a=b"),
    ("b=%2sf%2a", "b=%252sf*"),
    ("b=%2%2af%2a", "b=%252*f*"),
    ("b=%%2a", "b=%25*"),
    ("id=0&value=%", "id=0&value=%25"),
    ("a=b,c", "a=b%2Cc"),
];

#[test]
fn stringifier() {
    let mut failed = Vec::new();
    for &(pairs, want) in SERIALIZED {
        let got = form::serialize(pairs.iter().copied());
        if got != want {
            failed.push(format!("{pairs:?}: got {got:?}, want {want:?}"));
        }
    }
    for &(input, want) in ROUND_TRIPS {
        let got = form::serialize(form::parse(input.as_bytes()));
        if got != want {
            failed.push(format!("{input:?}: got {got:?}, want {want:?}"));
        }
    }
    let total = SERIALIZED.len() + ROUND_TRIPS.len();
    println!(
        "urlsearchparams-stringifier: {} pass, 0 skip, {} fail",
        total - failed.len(),
        failed.len()
    );
    assert_eq!(total, 26);
    assert!(failed.is_empty(), "{failed:#?}");
}
