//! The URL record the parser fills in, and the URL serializer (URL
//! Standard §4.5) that turns a record into a [`Url`].

use alloc::string::String;
use alloc::vec::Vec;
use core::fmt::Write;

use crate::Url;

/// A URL's path: a list of segments, or an opaque path.
#[derive(Clone, Debug)]
pub(crate) enum Path {
    List(Vec<String>),
    Opaque(String),
}

/// A URL record (§4.1) with every component spelled out; hosts are kept
/// as their serializations.
#[derive(Clone, Debug)]
pub(crate) struct Record {
    pub(crate) scheme: String,
    pub(crate) username: String,
    pub(crate) password: String,
    pub(crate) host: Option<String>,
    pub(crate) port: Option<u16>,
    pub(crate) path: Path,
    pub(crate) query: Option<String>,
    pub(crate) fragment: Option<String>,
}

pub(crate) fn is_special_scheme(scheme: &str) -> bool {
    matches!(scheme, "ftp" | "file" | "http" | "https" | "ws" | "wss")
}

pub(crate) fn default_port(scheme: &str) -> Option<u16> {
    match scheme {
        "ftp" => Some(21),
        "http" | "ws" => Some(80),
        "https" | "wss" => Some(443),
        _ => None,
    }
}

/// Whether `s` is a normalized Windows drive letter: an ASCII letter
/// and `:`.
pub(crate) fn is_normalized_drive_letter(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() == 2 && b[0].is_ascii_alphabetic() && b[1] == b':'
}

impl Record {
    pub(crate) fn new() -> Record {
        Record {
            scheme: String::new(),
            username: String::new(),
            password: String::new(),
            host: None,
            port: None,
            path: Path::List(Vec::new()),
            query: None,
            fragment: None,
        }
    }

    pub(crate) fn is_special(&self) -> bool {
        is_special_scheme(&self.scheme)
    }

    pub(crate) fn push_segment(&mut self, segment: String) {
        if let Path::List(segments) = &mut self.path {
            segments.push(segment);
        }
    }

    pub(crate) fn path_is_empty_list(&self) -> bool {
        matches!(&self.path, Path::List(s) if s.is_empty())
    }

    /// Shorten a URL's path (§4.1).
    pub(crate) fn shorten_path(&mut self) {
        let file = self.scheme == "file";
        if let Path::List(segments) = &mut self.path {
            if file && segments.len() == 1 && is_normalized_drive_letter(&segments[0]) {
                return;
            }
            segments.pop();
        }
    }

    /// Reads the components back out of a serialized URL.
    pub(crate) fn from_url(url: &Url) -> Record {
        let pathname = url.pathname();
        let path = if url.opaque_path {
            Path::Opaque(pathname.into())
        } else if pathname.is_empty() {
            Path::List(Vec::new())
        } else {
            Path::List(pathname[1..].split('/').map(String::from).collect())
        };
        Record {
            scheme: url.scheme().into(),
            username: url.username().into(),
            password: url.password().into(),
            host: url.has_host.then(|| url.hostname().into()),
            port: url.port,
            path,
            query: url.query().map(String::from),
            fragment: url.fragment().map(String::from),
        }
    }

    /// An upper bound on the length of the serialization.
    fn serialized_len(&self) -> usize {
        // `:`, `//`, `:` and `@` around the credentials, `:` and five port
        // digits, or `/.` in front of a path when there is no host
        const PUNCTUATION: usize = 1 + 2 + 2 + 6;
        let path = match &self.path {
            Path::Opaque(p) => p.len(),
            Path::List(segments) => segments.iter().map(|s| s.len() + 1).sum(),
        };
        let optional = |s: &Option<String>| s.as_ref().map_or(0, |s| s.len() + 1);
        self.scheme.len()
            + PUNCTUATION
            + self.username.len()
            + self.password.len()
            + self.host.as_ref().map_or(0, String::len)
            + path
            + optional(&self.query)
            + optional(&self.fragment)
    }

    /// The URL serializer, recording where each component lands.
    pub(crate) fn into_url(self) -> Url {
        let mut s = String::with_capacity(self.serialized_len());
        s.push_str(&self.scheme);
        let scheme_end = s.len();
        s.push(':');
        let (username_end, host_start, host_end);
        if let Some(host) = &self.host {
            s.push_str("//");
            s.push_str(&self.username);
            username_end = s.len();
            if !self.password.is_empty() {
                s.push(':');
                s.push_str(&self.password);
            }
            if !self.username.is_empty() || !self.password.is_empty() {
                s.push('@');
            }
            host_start = s.len();
            s.push_str(host);
            host_end = s.len();
            if let Some(port) = self.port {
                let _ = write!(s, ":{port}");
            }
        } else {
            username_end = s.len();
            host_start = s.len();
            host_end = s.len();
            if let Path::List(segments) = &self.path
                && segments.len() > 1
                && segments[0].is_empty()
            {
                s.push_str("/.");
            }
        }
        let path_start = s.len();
        match &self.path {
            Path::Opaque(p) => s.push_str(p),
            Path::List(segments) => {
                for segment in segments {
                    s.push('/');
                    s.push_str(segment);
                }
            }
        }
        let query_start = self.query.as_ref().map(|q| {
            let start = s.len();
            s.push('?');
            s.push_str(q);
            start
        });
        let fragment_start = self.fragment.as_ref().map(|f| {
            let start = s.len();
            s.push('#');
            s.push_str(f);
            start
        });
        Url {
            serialization: s,
            scheme_end,
            username_end,
            host_start,
            host_end,
            path_start,
            query_start,
            fragment_start,
            port: self.port,
            has_host: self.host.is_some(),
            opaque_path: matches!(self.path, Path::Opaque(_)),
        }
    }
}
