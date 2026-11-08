//! The web-platform-tests URL data, vendored in `data/` (see
//! `data/README.md` for the source and `data/LICENSE-WPT.md` for the
//! BSD-3-Clause license).
//!
//! Each test sorts every case into pass, idna-skip (the parser returned
//! `IdnaUnsupported`, from parsing or from the origin, so the case is not
//! decided) or fail, prints the
//! three counts and the skipped inputs, and requires zero failures.

// the reader keeps number values the data never needs
#[allow(dead_code)]
mod json;

use json::Json;
use torajs_url::{ParseError, Url};

fn data(name: &str) -> Json {
    Json::load(&format!("{}/tests/data/{name}", env!("CARGO_MANIFEST_DIR")))
}

#[derive(Default)]
struct Tally {
    pass: usize,
    skipped: Vec<String>,
    failed: Vec<String>,
}

impl Tally {
    fn total(&self) -> usize {
        self.pass + self.skipped.len() + self.failed.len()
    }

    fn report(&self, name: &str) {
        println!(
            "{name}: pass {} / idna-skip {} / fail {}",
            self.pass,
            self.skipped.len(),
            self.failed.len()
        );
        for s in &self.skipped {
            println!("  idna-skip {s}");
        }
        for f in &self.failed {
            println!("  FAIL {f}");
        }
    }

    /// Records a case decided by `check`, unless the parse needed IDNA.
    fn record(
        &mut self,
        input: &str,
        parsed: &Result<Url, ParseError>,
        check: impl FnOnce() -> Result<(), Miss>,
    ) {
        if parsed.as_ref().err() == Some(&ParseError::IdnaUnsupported) {
            self.skipped.push(format!("{input:?}"));
            return;
        }
        match check() {
            Ok(()) => self.pass += 1,
            Err(Miss::Idna(what)) => self.skipped.push(format!("{input:?} ({what})")),
            Err(Miss::Fail(why)) => self.failed.push(format!("{input:?}: {why}")),
        }
    }
}

/// Why a case did not pass: a later step needed IDNA, or a wrong value.
enum Miss {
    Idna(&'static str),
    Fail(String),
}

impl From<String> for Miss {
    fn from(why: String) -> Miss {
        Miss::Fail(why)
    }
}

const GETTERS: [&str; 10] = [
    "href", "protocol", "username", "password", "host", "hostname", "port", "pathname", "search",
    "hash",
];

fn getter<'a>(url: &'a Url, name: &str) -> &'a str {
    match name {
        "href" => url.href(),
        "protocol" => url.protocol(),
        "username" => url.username(),
        "password" => url.password(),
        "host" => url.host(),
        "hostname" => url.hostname(),
        "port" => url.port(),
        "pathname" => url.pathname(),
        "search" => url.search(),
        "hash" => url.hash(),
        _ => unreachable!(),
    }
}

fn check_case(case: &Json, parsed: &Result<Url, ParseError>) -> Result<(), Miss> {
    if case.get("failure").is_some_and(Json::is_true) {
        return match parsed {
            Err(_) => Ok(()),
            Ok(url) => Err(format!("expected failure, got {}", url.href()).into()),
        };
    }
    let url = parsed
        .as_ref()
        .map_err(|e| format!("unexpected error {e:?}"))?;
    for name in GETTERS {
        let want = case
            .get(name)
            .unwrap_or_else(|| panic!("case without {name}"))
            .str();
        if getter(url, name) != want {
            return Err(format!("{name}: got {:?}, want {want:?}", getter(url, name)).into());
        }
    }
    if let Some(origin) = case.get("origin") {
        let got = match url.origin() {
            Ok(got) => got.to_string(),
            Err(ParseError::IdnaUnsupported) => return Err(Miss::Idna("origin")),
            Err(e) => return Err(format!("origin: {e:?}").into()),
        };
        if got != origin.str() {
            return Err(format!("origin: got {got:?}, want {:?}", origin.str()).into());
        }
    }
    Ok(())
}

#[test]
fn urltestdata() {
    let mut tally = Tally::default();
    for case in data("urltestdata.json").arr() {
        if let Json::Str(_) = case {
            continue;
        }
        let input = case.get("input").expect("input").str();
        let base = match case.get("base").and_then(Json::opt_str) {
            None => Ok(None),
            Some(b) => Url::parse(b, None).map(Some),
        };
        let parsed = match base {
            Ok(base) => Url::parse(input, base.as_ref()),
            Err(e) => Err(e),
        };
        tally.record(input, &parsed, || check_case(case, &parsed));
    }
    tally.report("urltestdata.json");
    assert_eq!(tally.total(), 896);
    assert!(tally.failed.is_empty());
}

/// Each host as `https://{input}/x` parses, as `toascii.window.js` does.
#[test]
fn toascii() {
    let mut tally = Tally::default();
    for case in data("toascii.json").arr() {
        if let Json::Str(_) = case {
            continue;
        }
        let input = case.get("input").expect("input").str();
        let want = case.get("output").expect("output").opt_str();
        let parsed = Url::parse(&format!("https://{input}/x"), None);
        tally.record(input, &parsed, || match (want, &parsed) {
            (None, Err(_)) => Ok(()),
            (Some(host), Ok(url))
                if url.host() == host && url.hostname() == host && url.pathname() == "/x" =>
            {
                Ok(())
            }
            (want, got) => Err(format!("want {want:?}, got {got:?}").into()),
        });
    }
    tally.report("toascii.json");
    assert_eq!(tally.total(), 87);
    assert!(tally.failed.is_empty());
}

/// UTF-8 query and fragment encoding, as `percent-encoding.window.js`
/// checks it; the other encodings in the data are a caller's concern.
#[test]
fn percent_encoding() {
    let mut tally = Tally::default();
    for case in data("percent-encoding.json").arr() {
        if let Json::Str(_) = case {
            continue;
        }
        let input = case.get("input").expect("input").str();
        let want = case
            .get("output")
            .and_then(|o| o.get("utf-8"))
            .expect("utf-8")
            .str();
        let parsed = Url::parse(
            &format!("https://doesnotmatter.invalid/?{input}#{input}"),
            None,
        );
        tally.record(input, &parsed, || {
            let url = parsed.as_ref().map_err(|e| format!("{e:?}"))?;
            let (search, hash) = (format!("?{want}"), format!("#{want}"));
            if url.search() == search && url.hash() == hash {
                Ok(())
            } else {
                Err(format!("got {} {}", url.search(), url.hash()).into())
            }
        });
    }
    tally.report("percent-encoding.json");
    assert_eq!(tally.total(), 7);
    assert!(tally.failed.is_empty());
}

/// Runs the setter `name` with `value` on `url`.
fn set(url: &mut Url, name: &str, value: &str) -> Result<(), ParseError> {
    match name {
        "href" => url.set_href(value)?,
        "protocol" => url.set_protocol(value),
        "username" => url.set_username(value),
        "password" => url.set_password(value),
        "host" => url.set_host(value)?,
        "hostname" => url.set_hostname(value)?,
        "port" => url.set_port(value),
        "pathname" => url.set_pathname(value),
        "search" => url.set_search(value),
        "hash" => url.set_hash(value),
        _ => unreachable!("setter {name}"),
    }
    Ok(())
}

/// Each case of `setters_tests.json`: the URL parsed from `href`, the
/// attribute set to `new_value`, then every expected getter.
#[test]
fn setters() {
    let mut tally = Tally::default();
    let Json::Obj(attrs) = data("setters_tests.json") else {
        panic!("the setters data is an object");
    };
    for (name, cases) in attrs.iter().filter(|(name, _)| *name != "comment") {
        for case in cases.arr() {
            let href = case.get("href").expect("href").str();
            let value = case.get("new_value").expect("new_value").str();
            let label = format!("{name} = {value:?} on {href}");
            let after = Url::parse(href, None).and_then(|mut url| {
                set(&mut url, name, value)?;
                Ok(url)
            });
            tally.record(&label, &after, || {
                let url = after.as_ref().map_err(|e| format!("{e:?}"))?;
                let Some(Json::Obj(expected)) = case.get("expected") else {
                    panic!("a case without expected");
                };
                for (getter_name, want) in expected {
                    let (got, want) = (getter(url, getter_name), want.str());
                    if got != want {
                        return Err(format!("{getter_name}: got {got:?}, want {want:?}").into());
                    }
                }
                Ok(())
            });
        }
    }
    tally.report("setters_tests.json");
    assert_eq!(tally.total(), 278);
    assert!(tally.failed.is_empty());
}
