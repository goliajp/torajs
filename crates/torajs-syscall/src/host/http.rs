//! The shape of an HTTP exchange, the same on every host: the request a
//! client is handed and the response it fills in.

use core::ffi::CStr;

/// One HTTP request for the host's client to send.
pub struct HttpRequest<'a> {
    pub url: &'a CStr,
    /// The method as it goes on the request line.
    pub method: &'a CStr,
    /// Each header as a `name: value` line, without the line break.
    pub headers: &'a [&'a CStr],
    /// The request body; `None` sends none.
    pub body: Option<&'a [u8]>,
}

/// What came back for a request: the last response, when redirects
/// were followed.
#[derive(Debug, Default)]
pub struct HttpResponse {
    pub status: i64,
    /// The reason phrase of the status line; empty where the protocol
    /// has none (HTTP/2).
    pub status_text: Vec<u8>,
    /// The URL the response came from.
    pub url: Vec<u8>,
    /// How many redirects were followed to reach it.
    pub redirects: u32,
    /// Each header as a name and a value, in the order received, the
    /// value trimmed of surrounding spaces and tabs.
    pub headers: Vec<(Vec<u8>, Vec<u8>)>,
    pub body: Vec<u8>,
}

impl HttpResponse {
    /// Take one raw header line as a client hands it over: a status
    /// line starts a new response (a redirect's or an interim
    /// response's headers are dropped), a line with no colon (the empty
    /// line ending the section) is skipped, and any other line is a
    /// header.
    #[inline]
    pub fn header_line(&mut self, line: &[u8]) {
        let line = line.strip_suffix(b"\n").unwrap_or(line);
        let line = line.strip_suffix(b"\r").unwrap_or(line);
        if line.starts_with(b"HTTP/") {
            self.headers.clear();
            // `HTTP/1.1 200 OK`: the phrase is whatever follows the code
            let mut parts = line.splitn(3, |&b| b == b' ');
            parts.next();
            parts.next();
            self.status_text = parts.next().unwrap_or(b"").to_vec();
            return;
        }
        let Some(colon) = line.iter().position(|&b| b == b':') else {
            return;
        };
        let ws = |b: &u8| *b == b' ' || *b == b'\t';
        let value = &line[colon + 1..];
        let start = value.iter().position(|b| !ws(b)).unwrap_or(value.len());
        let end = value.iter().rposition(|b| !ws(b)).map_or(start, |e| e + 1);
        (self.headers).push((line[..colon].to_vec(), value[start..end].to_vec()));
    }
}

#[cfg(test)]
mod tests {
    use super::HttpResponse;

    fn fed(lines: &[&[u8]]) -> HttpResponse {
        let mut r = HttpResponse::default();
        for l in lines {
            r.header_line(l);
        }
        r
    }

    #[test]
    fn a_status_line_names_the_phrase_and_headers_follow() {
        let r = fed(&[
            b"HTTP/1.1 404 Not Found\r\n",
            b"Content-Type:  text/plain \r\n",
            b"X-Empty:\r\n",
            b"\r\n",
        ]);
        assert_eq!(r.status_text, b"Not Found");
        let want: Vec<(Vec<u8>, Vec<u8>)> = vec![
            (b"Content-Type".to_vec(), b"text/plain".to_vec()),
            (b"X-Empty".to_vec(), Vec::new()),
        ];
        assert_eq!(r.headers, want);
    }

    #[test]
    fn a_redirect_leaves_only_the_last_response() {
        let r = fed(&[
            b"HTTP/1.1 302 Found\r\n",
            b"Location: /b\r\n",
            b"\r\n",
            b"HTTP/2 200\r\n",
            b"a: 1\r\n",
            b"\r\n",
        ]);
        assert_eq!(r.status_text, b"");
        assert_eq!(r.headers, vec![(b"a".to_vec(), b"1".to_vec())]);
    }
}
