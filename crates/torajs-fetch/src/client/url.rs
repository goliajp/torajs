//! The URLs the runtime's own client takes: `http://` to an IPv4
//! literal or `localhost`, an optional port, and a path and query that
//! need no rewriting. Every URL outside that set (another scheme, a
//! name to look up, a fragment, userinfo, a dot segment, a byte the URL
//! parser would percent-encode, an IPv4 spelling other than four plain
//! decimal parts) goes to the host's client instead, so no URL reads
//! differently on the two paths.

/// A URL the client sends to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Target {
    pub addr: [u8; 4],
    pub port: u16,
    /// The host and, when it is not 80, the port, as the URL spells
    /// them: the `Host` field and the authority of the response's URL.
    pub authority: Vec<u8>,
    /// The path and query, the request target: at least `/`.
    pub path: Vec<u8>,
}

/// Where a `Location` leads.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Resolved {
    Covered(Target),
    /// An absolute URL the host's client follows.
    Other(Vec<u8>),
}

/// A byte a path or query keeps as it is on every URL reader: printable
/// ASCII but the ones the WHATWG percent-encode sets (and `\`, which
/// reads as `/` in an http URL) treat specially.
fn plain(b: u8) -> bool {
    (0x21..=0x7E).contains(&b) && !b"\"#'<>\\^`{|}".contains(&b)
}

/// A dot segment, which URL parsers resolve away.
fn dot_segment(seg: &[u8]) -> bool {
    let s = seg.to_ascii_lowercase();
    matches!(
        s.as_slice(),
        b"." | b".." | b"%2e" | b"%2e%2e" | b".%2e" | b"%2e."
    )
}

/// A decimal number of `max_digits` at most, without a leading zero.
fn decimal(s: &[u8], max_digits: usize) -> Option<u32> {
    let ok = !s.is_empty()
        && s.len() <= max_digits
        && s.iter().all(u8::is_ascii_digit)
        && (s[0] != b'0' || s.len() == 1);
    ok.then(|| s.iter().fold(0u32, |n, d| n * 10 + u32::from(d - b'0')))
}

fn host_addr(host: &[u8]) -> Option<[u8; 4]> {
    if host == b"localhost" {
        return Some([127, 0, 0, 1]);
    }
    let mut out = [0u8; 4];
    let mut parts = host.split(|&b| b == b'.');
    for slot in &mut out {
        *slot = u8::try_from(decimal(parts.next()?, 3)?).ok()?;
    }
    parts.next().is_none().then_some(out)
}

impl Target {
    /// The covered URL `url` names, if it is one.
    pub(crate) fn parse(url: &[u8]) -> Option<Target> {
        if !cfg!(target_os = "macos") {
            // elsewhere fetch keeps its one path until this one is
            // verified there
            return None;
        }
        let rest = url.strip_prefix(b"http://")?;
        let end = (rest.iter())
            .position(|&b| b == b'/' || b == b'?')
            .unwrap_or(rest.len());
        let (authority, tail) = rest.split_at(end);
        let (host, port) = match authority.iter().position(|&b| b == b':') {
            Some(i) => (&authority[..i], decimal(&authority[i + 1..], 5)?),
            None => (authority, 80),
        };
        let port = u16::try_from(port).ok().filter(|&p| p != 0)?;
        let addr = host_addr(host)?;
        if !tail.iter().all(|&b| plain(b)) {
            return None;
        }
        let path_end = tail.iter().position(|&b| b == b'?').unwrap_or(tail.len());
        if tail[..path_end].split(|&b| b == b'/').any(dot_segment) {
            return None;
        }
        let mut path = Vec::with_capacity(tail.len() + 1);
        if !tail.starts_with(b"/") {
            path.push(b'/');
        }
        path.extend_from_slice(tail);
        let mut authority = host.to_vec();
        if port != 80 {
            authority.push(b':');
            authority.extend_from_slice(port.to_string().as_bytes());
        }
        Some(Target {
            addr,
            port,
            authority,
            path,
        })
    }

    /// The URL as the response reports it.
    pub(crate) fn url(&self) -> Vec<u8> {
        let mut out = b"http://".to_vec();
        out.extend_from_slice(&self.authority);
        out.extend_from_slice(&self.path);
        out
    }

    /// Where the `Location` value `loc` leads from here.
    pub(crate) fn resolve(&self, loc: &[u8]) -> Resolved {
        let abs = if has_scheme(loc) {
            loc.to_vec()
        } else if loc.starts_with(b"//") {
            [&b"http:"[..], loc].concat()
        } else {
            let mut out = b"http://".to_vec();
            out.extend_from_slice(&self.authority);
            let query = self.path.iter().position(|&b| b == b'?');
            let path = &self.path[..query.unwrap_or(self.path.len())];
            if loc.is_empty() {
                // the base itself (it has no fragment)
                out.extend_from_slice(&self.path);
            } else if loc.starts_with(b"?") {
                out.extend_from_slice(path);
            } else if !loc.starts_with(b"/") {
                // the reference replaces the last segment
                let dir = path.iter().rposition(|&b| b == b'/').map_or(0, |i| i + 1);
                out.extend_from_slice(&path[..dir]);
            }
            out.extend_from_slice(loc);
            out
        };
        match Target::parse(&abs) {
            Some(t) => Resolved::Covered(t),
            None => Resolved::Other(abs),
        }
    }
}

/// Whether `s` starts with a URL scheme and its colon.
fn has_scheme(s: &[u8]) -> bool {
    let Some(colon) = s.iter().position(|&b| b == b':') else {
        return false;
    };
    let scheme = &s[..colon];
    scheme.first().is_some_and(u8::is_ascii_alphabetic)
        && (scheme.iter()).all(|&b| b.is_ascii_alphanumeric() || b"+-.".contains(&b))
}

#[cfg(all(test, target_os = "macos"))]
mod tests {
    use super::*;

    fn t(url: &str) -> Option<Target> {
        Target::parse(url.as_bytes())
    }

    #[test]
    fn covered_urls_read_as_the_url_parser_reads_them() {
        let a = t("http://127.0.0.1:8080").unwrap();
        assert_eq!(a.addr, [127, 0, 0, 1]);
        assert_eq!(a.port, 8080);
        assert_eq!(a.url(), b"http://127.0.0.1:8080/");
        let b = t("http://localhost/f?q=1").unwrap();
        assert_eq!((b.port, b.path.as_slice()), (80, &b"/f?q=1"[..]));
        assert_eq!(b.authority, b"localhost");
        assert_eq!(
            t("http://10.0.0.1:80?x").unwrap().url(),
            b"http://10.0.0.1/?x"
        );
    }

    #[test]
    fn every_other_url_goes_to_the_host_client() {
        for url in [
            "https://127.0.0.1/",
            "HTTP://127.0.0.1/",
            "http://example.com/",
            "http://127.1/",
            "http://127.0.0.01/",
            "http://0x7f.0.0.1/",
            "http://u@127.0.0.1/",
            "http://127.0.0.1:/",
            "http://127.0.0.1:0/",
            "http://127.0.0.1:65536/",
            "http://127.0.0.1/a#b",
            "http://127.0.0.1/a b",
            "http://127.0.0.1/\u{e9}",
            "http://127.0.0.1/a/../b",
            "http://127.0.0.1/%2E/b",
            "http://127.0.0.1/a\\b",
            "http://127.0.0.1/?it's",
            "http://[::1]/",
            "http:///x",
        ] {
            assert_eq!(t(url), None, "{url}");
        }
    }

    #[test]
    fn a_location_resolves_against_the_url() {
        let base = t("http://127.0.0.1:9/a/b?q").unwrap();
        let covered = |loc: &str| match base.resolve(loc.as_bytes()) {
            Resolved::Covered(t) => String::from_utf8(t.url()).unwrap(),
            Resolved::Other(u) => panic!("{loc} -> {}", String::from_utf8_lossy(&u)),
        };
        assert_eq!(covered("/"), "http://127.0.0.1:9/");
        assert_eq!(covered("c"), "http://127.0.0.1:9/a/c");
        assert_eq!(covered("?r"), "http://127.0.0.1:9/a/b?r");
        assert_eq!(covered(""), "http://127.0.0.1:9/a/b?q");
        assert_eq!(covered("//localhost:7/x"), "http://localhost:7/x");
        assert_eq!(covered("http://10.0.0.2/"), "http://10.0.0.2/");
        assert_eq!(
            base.resolve(b"https://h.test/x"),
            Resolved::Other(b"https://h.test/x".to_vec())
        );
        assert_eq!(
            base.resolve(b"../x"),
            Resolved::Other(b"http://127.0.0.1:9/a/../x".to_vec())
        );
    }
}
