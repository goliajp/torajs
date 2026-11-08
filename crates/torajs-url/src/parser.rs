//! The basic URL parser (URL Standard §4.4), as a state machine over the
//! input's code points.
//!
//! The pointer is a byte offset into the input, always on a code point
//! boundary; "decrease by one" steps back over one whole code point.

use alloc::borrow::Cow;
use alloc::string::String;
use core::mem;

use crate::ParseError;
use crate::percent::{self, EncodeSet};
use crate::serialize::{Path, Record, default_port, is_special_scheme};

mod authority;
mod states;

/// The parser's states (§4.4).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum State {
    SchemeStart,
    Scheme,
    NoScheme,
    SpecialRelativeOrAuthority,
    PathOrAuthority,
    Relative,
    RelativeSlash,
    SpecialAuthoritySlashes,
    SpecialAuthorityIgnoreSlashes,
    Authority,
    Host,
    Port,
    File,
    FileSlash,
    FileHost,
    PathStart,
    Path,
    OpaquePath,
    Query,
    Fragment,
}

/// The pointer before the first code point; the step after it lands on 0.
const BEFORE_START: usize = usize::MAX;

/// The state override of a setter's run of the parser (§6.1): where the
/// run starts, and which steps end it early.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Override {
    SchemeStart,
    Host,
    Hostname,
    Port,
    PathStart,
    Query,
    Fragment,
}

/// Runs the basic URL parser on `input` against `base`, writing into `url`.
pub(crate) fn parse(
    input: &str,
    base: Option<&Record>,
    url: &mut Record,
) -> Result<(), ParseError> {
    let input = input.trim_matches(|c: char| c <= ' ');
    run(input, base, url, None)
}

/// Runs the basic URL parser on `input` over the existing `url`, from
/// the state `over` names. The input keeps its leading and trailing
/// spaces and controls, and a failure keeps what was set before it.
pub(crate) fn parse_override(
    input: &str,
    url: &mut Record,
    over: Override,
) -> Result<(), ParseError> {
    run(input, None, url, Some(over))
}

fn run(
    input: &str,
    base: Option<&Record>,
    url: &mut Record,
    over: Option<Override>,
) -> Result<(), ParseError> {
    let input = if input.contains(['\t', '\n', '\r']) {
        Cow::Owned(
            input
                .chars()
                .filter(|c| !matches!(c, '\t' | '\n' | '\r'))
                .collect(),
        )
    } else {
        Cow::Borrowed(input)
    };
    let state = match over {
        None | Some(Override::SchemeStart) => State::SchemeStart,
        Some(Override::Host | Override::Hostname) => State::Host,
        Some(Override::Port) => State::Port,
        Some(Override::PathStart) => State::PathStart,
        Some(Override::Query) => State::Query,
        Some(Override::Fragment) => State::Fragment,
    };
    let mut parser = Parser {
        input: &input,
        p: 0,
        state,
        buffer: String::new(),
        at_sign_seen: false,
        inside_brackets: false,
        password_token_seen: false,
        over,
        done: false,
        base,
        url,
    };
    parser.run()
}

struct Parser<'a> {
    input: &'a str,
    /// The pointer: a byte offset into `input`, or [`BEFORE_START`].
    p: usize,
    state: State,
    buffer: String,
    at_sign_seen: bool,
    inside_brackets: bool,
    password_token_seen: bool,
    /// The state override of a setter's run.
    over: Option<Override>,
    /// A step under the state override ended the run without failing.
    done: bool,
    base: Option<&'a Record>,
    url: &'a mut Record,
}

impl Parser<'_> {
    fn run(&mut self) -> Result<(), ParseError> {
        loop {
            let c = self.at(self.p);
            match self.state {
                State::SchemeStart => self.scheme_start(c)?,
                State::Scheme => self.scheme(c)?,
                State::NoScheme => self.no_scheme(c)?,
                State::SpecialRelativeOrAuthority => self.special_relative_or_authority(c),
                State::PathOrAuthority => self.path_or_authority(c),
                State::Relative => self.relative(c),
                State::RelativeSlash => self.relative_slash(c),
                State::SpecialAuthoritySlashes => self.special_authority_slashes(c),
                State::SpecialAuthorityIgnoreSlashes => {
                    if !matches!(c, Some('/' | '\\')) {
                        self.state = State::Authority;
                        self.back();
                    }
                }
                State::Authority => self.authority(c)?,
                State::Host => self.host(c)?,
                State::Port => self.port(c)?,
                State::File => self.file(c),
                State::FileSlash => self.file_slash(c),
                State::FileHost => self.file_host(c)?,
                State::PathStart => self.path_start(c),
                State::Path => self.path(c),
                State::OpaquePath => self.opaque_path(c),
                State::Query => self.query(c),
                State::Fragment => {
                    if let Some(c) = c {
                        let fragment = self.url.fragment.get_or_insert_default();
                        percent::encode_char(fragment, c, EncodeSet::FRAGMENT);
                    }
                }
            }
            if self.done || self.p == self.input.len() {
                return Ok(());
            }
            self.p = self.next(self.p);
        }
    }

    /// The code point at byte offset `p`; `None` at the end of the input.
    fn at(&self, p: usize) -> Option<char> {
        self.input.get(p..).and_then(|rest| rest.chars().next())
    }

    /// The offset of the code point after the one at `p`.
    fn next(&self, p: usize) -> usize {
        if p == BEFORE_START {
            0
        } else {
            p + self.at(p).map_or(0, char::len_utf8)
        }
    }

    /// Decreases the pointer by one code point.
    fn back(&mut self) {
        self.p = self
            .input
            .get(..self.p)
            .and_then(|before| before.char_indices().next_back())
            .map_or(BEFORE_START, |(i, _)| i);
    }

    fn remaining_starts_with(&self, c: char) -> bool {
        self.p != self.input.len() && self.at(self.next(self.p)) == Some(c)
    }

    /// Whether `c` ends an authority, host or port: EOF, `/`, `?`, `#`,
    /// or `\` in a special URL.
    fn ends_authority(&self, c: Option<char>) -> bool {
        match c {
            None | Some('/' | '?' | '#') => true,
            Some('\\') => self.url.is_special(),
            Some(_) => false,
        }
    }

    fn start_query(&mut self) {
        self.url.query = Some(String::new());
        self.state = State::Query;
    }

    fn start_fragment(&mut self) {
        self.url.fragment = Some(String::new());
        self.state = State::Fragment;
    }

    fn scheme_start(&mut self, c: Option<char>) -> Result<(), ParseError> {
        match c {
            Some(c) if c.is_ascii_alphabetic() => {
                self.buffer.push(c.to_ascii_lowercase());
                self.state = State::Scheme;
            }
            _ if self.over.is_some() => return Err(ParseError::MissingScheme),
            _ => {
                self.state = State::NoScheme;
                self.back();
            }
        }
        Ok(())
    }

    /// Whether the protocol setter keeps the scheme: the new one is
    /// special and the old one is not, or the other way round, or the
    /// URL would become a `file` URL with credentials or a port, or is
    /// a `file` URL with an empty host.
    fn scheme_change_refused(&self) -> bool {
        let url = &*self.url;
        url.is_special() != is_special_scheme(&self.buffer)
            || (self.buffer == "file"
                && (!url.username.is_empty() || !url.password.is_empty() || url.port.is_some()))
            || (url.scheme == "file" && url.host.as_deref() == Some(""))
    }

    fn scheme(&mut self, c: Option<char>) -> Result<(), ParseError> {
        match c {
            Some(c) if c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.') => {
                self.buffer.push(c.to_ascii_lowercase());
            }
            Some(':') if self.over.is_some() => {
                if !self.scheme_change_refused() {
                    self.url.scheme = mem::take(&mut self.buffer);
                    if self.url.port == default_port(&self.url.scheme) {
                        self.url.port = None;
                    }
                }
                self.done = true;
            }
            Some(':') => {
                self.url.scheme = mem::take(&mut self.buffer);
                let special = self.url.is_special();
                if self.url.scheme == "file" {
                    self.state = State::File;
                } else if special && self.base.is_some_and(|b| b.scheme == self.url.scheme) {
                    self.state = State::SpecialRelativeOrAuthority;
                } else if special {
                    self.state = State::SpecialAuthoritySlashes;
                } else if self.remaining_starts_with('/') {
                    self.state = State::PathOrAuthority;
                    self.p += 1;
                } else {
                    self.url.path = Path::Opaque(String::new());
                    self.state = State::OpaquePath;
                }
            }
            _ if self.over.is_some() => return Err(ParseError::MissingScheme),
            _ => {
                // not a scheme after all: start over from the first code point
                self.buffer.clear();
                self.state = State::NoScheme;
                self.p = BEFORE_START;
            }
        }
        Ok(())
    }

    fn no_scheme(&mut self, c: Option<char>) -> Result<(), ParseError> {
        let Some(base) = self.base else {
            return Err(ParseError::MissingScheme);
        };
        if let Path::Opaque(_) = base.path {
            if c != Some('#') {
                return Err(ParseError::MissingScheme);
            }
            self.url.scheme = base.scheme.clone();
            self.url.path = base.path.clone();
            self.url.query = base.query.clone();
            self.start_fragment();
        } else {
            self.state = if base.scheme == "file" {
                State::File
            } else {
                State::Relative
            };
            self.back();
        }
        Ok(())
    }

    fn special_relative_or_authority(&mut self, c: Option<char>) {
        if c == Some('/') && self.remaining_starts_with('/') {
            self.state = State::SpecialAuthorityIgnoreSlashes;
            self.p += 1;
        } else {
            self.state = State::Relative;
            self.back();
        }
    }

    fn path_or_authority(&mut self, c: Option<char>) {
        if c == Some('/') {
            self.state = State::Authority;
        } else {
            self.state = State::Path;
            self.back();
        }
    }

    fn copy_authority_from_base(&mut self) {
        if let Some(base) = self.base {
            self.url.username = base.username.clone();
            self.url.password = base.password.clone();
            self.url.host = base.host.clone();
            self.url.port = base.port;
        }
    }

    fn relative(&mut self, c: Option<char>) {
        let Some(base) = self.base else { return };
        self.url.scheme = base.scheme.clone();
        if c == Some('/') || (c == Some('\\') && self.url.is_special()) {
            self.state = State::RelativeSlash;
            return;
        }
        self.copy_authority_from_base();
        self.url.path = base.path.clone();
        self.url.query = base.query.clone();
        match c {
            Some('?') => self.start_query(),
            Some('#') => self.start_fragment(),
            Some(_) => {
                self.url.query = None;
                self.url.shorten_path();
                self.state = State::Path;
                self.back();
            }
            None => {}
        }
    }

    fn relative_slash(&mut self, c: Option<char>) {
        if self.url.is_special() && matches!(c, Some('/' | '\\')) {
            self.state = State::SpecialAuthorityIgnoreSlashes;
        } else if c == Some('/') {
            self.state = State::Authority;
        } else {
            self.copy_authority_from_base();
            self.state = State::Path;
            self.back();
        }
    }

    fn special_authority_slashes(&mut self, c: Option<char>) {
        self.state = State::SpecialAuthorityIgnoreSlashes;
        if c == Some('/') && self.remaining_starts_with('/') {
            self.p += 1;
        } else {
            self.back();
        }
    }
}
