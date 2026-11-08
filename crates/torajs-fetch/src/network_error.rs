//! The message of the TypeError a failed request rejects `fetch`'s
//! promise with. The Fetch standard says only that a network error
//! rejects with a TypeError; the wording follows bun's, which names the
//! failure the way the socket layer reports it.

use std::ffi::{CStr, CString};

use torajs_syscall::HttpError;

/// The message for a request to `url` that failed with `err`.
pub(crate) fn message(err: HttpError, url: &CStr) -> CString {
    let text: Vec<u8> = match err {
        HttpError::NoClient => b"fetch failed: this platform provides no HTTP client".to_vec(),
        HttpError::ConnectFailed => {
            b"ECONNREFUSED: Unable to connect. Is the computer able to access the url?".to_vec()
        }
        HttpError::HostNotFound => {
            let mut t = b"getaddrinfo ENOTFOUND ".to_vec();
            t.extend_from_slice(hostname(url.to_bytes()));
            t
        }
        HttpError::Transport => b"fetch failed".to_vec(),
    };
    // SAFETY: the fixed texts hold no NUL, and the host name is cut
    // from a C string's bytes
    unsafe { CString::from_vec_unchecked(text) }
}

/// The host name of an absolute URL: the authority without its
/// userinfo and port, and an IPv6 literal without its brackets.
fn hostname(url: &[u8]) -> &[u8] {
    let rest = match url.windows(3).position(|w| w == b"://") {
        Some(i) => &url[i + 3..],
        None => url,
    };
    let end = rest
        .iter()
        .position(|&b| matches!(b, b'/' | b'?' | b'#'))
        .unwrap_or(rest.len());
    let authority = &rest[..end];
    let host_port = match authority.iter().rposition(|&b| b == b'@') {
        Some(i) => &authority[i + 1..],
        None => authority,
    };
    if let Some(inner) = host_port.strip_prefix(b"[") {
        let close = inner.iter().position(|&b| b == b']').unwrap_or(inner.len());
        return &inner[..close];
    }
    match host_port.iter().position(|&b| b == b':') {
        Some(i) => &host_port[..i],
        None => host_port,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hostname_drops_scheme_userinfo_port_and_path() {
        assert_eq!(hostname(b"http://example.invalid/x"), b"example.invalid");
        assert_eq!(hostname(b"https://u:p@h.test:8443/a?b#c"), b"h.test");
        assert_eq!(hostname(b"http://h.test?q"), b"h.test");
        assert_eq!(hostname(b"http://[::1]:80/"), b"::1");
        assert_eq!(hostname(b"h.test:1"), b"h.test");
    }

    #[test]
    fn message_names_the_failure() {
        let url = c"http://nonexistent.invalid/";
        assert_eq!(
            message(HttpError::HostNotFound, url).as_bytes(),
            b"getaddrinfo ENOTFOUND nonexistent.invalid"
        );
        assert_eq!(
            message(HttpError::ConnectFailed, url).as_bytes(),
            b"ECONNREFUSED: Unable to connect. Is the computer able to access the url?"
        );
        assert_eq!(
            message(HttpError::Transport, url).as_bytes(),
            b"fetch failed"
        );
    }
}
