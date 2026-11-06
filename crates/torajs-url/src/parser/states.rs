//! The file, path, opaque path and query states of the basic URL parser.

use alloc::string::String;
use alloc::vec::Vec;
use core::mem;

use super::{Parser, State};
use crate::ParseError;
use crate::host;
use crate::percent::{self, EncodeSet};
use crate::serialize::{Path, is_normalized_drive_letter};

fn is_drive_letter(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() == 2 && b[0].is_ascii_alphabetic() && matches!(b[1], b':' | b'|')
}

fn starts_with_drive_letter(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() >= 2
        && b[0].is_ascii_alphabetic()
        && matches!(b[1], b':' | b'|')
        && (b.len() == 2 || matches!(b[2], b'/' | b'\\' | b'?' | b'#'))
}

fn is_single_dot(s: &str) -> bool {
    s == "." || s.eq_ignore_ascii_case("%2e")
}

fn is_double_dot(s: &str) -> bool {
    ["..", ".%2e", "%2e.", "%2e%2e"]
        .iter()
        .any(|d| s.eq_ignore_ascii_case(d))
}

impl Parser<'_> {
    /// The input from the pointer to the end.
    fn rest(&self) -> &str {
        self.input.get(self.p..).unwrap_or("")
    }

    pub(super) fn file(&mut self, c: Option<char>) {
        self.url.scheme = String::from("file");
        self.url.host = Some(String::new());
        if matches!(c, Some('/' | '\\')) {
            self.state = State::FileSlash;
            return;
        }
        if let Some(base) = self.base.filter(|b| b.scheme == "file") {
            self.url.host = base.host.clone();
            self.url.path = base.path.clone();
            self.url.query = base.query.clone();
            match c {
                Some('?') => self.start_query(),
                Some('#') => self.start_fragment(),
                Some(_) => {
                    self.url.query = None;
                    if starts_with_drive_letter(self.rest()) {
                        self.url.path = Path::List(Vec::new());
                    } else {
                        self.url.shorten_path();
                    }
                    self.state = State::Path;
                    self.back();
                }
                None => {}
            }
        } else {
            self.state = State::Path;
            self.back();
        }
    }

    pub(super) fn file_slash(&mut self, c: Option<char>) {
        if matches!(c, Some('/' | '\\')) {
            self.state = State::FileHost;
            return;
        }
        if let Some(base) = self.base.filter(|b| b.scheme == "file") {
            self.url.host = base.host.clone();
            if !starts_with_drive_letter(self.rest())
                && let Path::List(segments) = &base.path
                && let Some(first) = segments.first()
                && is_normalized_drive_letter(first)
            {
                self.url.push_segment(first.clone());
            }
        }
        self.state = State::Path;
        self.back();
    }

    pub(super) fn file_host(&mut self, c: Option<char>) -> Result<(), ParseError> {
        let Some(cp) = c.filter(|c| !matches!(*c, '/' | '\\' | '?' | '#')) else {
            self.back();
            if self.over.is_none() && is_drive_letter(&self.buffer) {
                // the buffer is kept: the path state reads it as the first segment
                self.state = State::Path;
            } else if self.buffer.is_empty() {
                self.url.host = Some(String::new());
                self.state = State::PathStart;
            } else {
                let mut host = host::parse(&self.buffer, !self.url.is_special())?;
                if host == "localhost" {
                    host.clear();
                }
                self.url.host = Some(host);
                self.buffer.clear();
                self.state = State::PathStart;
            }
            self.done = self.over.is_some();
            return Ok(());
        };
        self.buffer.push(cp);
        Ok(())
    }

    pub(super) fn path_start(&mut self, c: Option<char>) {
        if self.url.is_special() {
            self.state = State::Path;
            if !matches!(c, Some('/' | '\\')) {
                self.back();
            }
        } else if self.over.is_none() && c == Some('?') {
            self.start_query();
        } else if self.over.is_none() && c == Some('#') {
            self.start_fragment();
        } else if c.is_some() {
            self.state = State::Path;
            if c != Some('/') {
                self.back();
            }
        } else if self.over.is_some() && self.url.host.is_none() {
            self.url.push_segment(String::new());
        }
    }

    pub(super) fn path(&mut self, c: Option<char>) {
        let slash = c == Some('/') || (c == Some('\\') && self.url.is_special());
        let delimits = self.over.is_none() && matches!(c, Some('?' | '#'));
        let ends = slash || delimits || c.is_none();
        if !ends {
            if let Some(c) = c {
                percent::encode_char(&mut self.buffer, c, EncodeSet::PATH);
            }
            return;
        }
        let mut segment = mem::take(&mut self.buffer);
        if is_double_dot(&segment) {
            self.url.shorten_path();
            if !slash {
                self.url.push_segment(String::new());
            }
        } else if is_single_dot(&segment) {
            if !slash {
                self.url.push_segment(String::new());
            }
        } else {
            if self.url.scheme == "file"
                && self.url.path_is_empty_list()
                && is_drive_letter(&segment)
            {
                segment.replace_range(1..2, ":");
            }
            self.url.push_segment(segment);
        }
        match c {
            Some('?') => self.start_query(),
            Some('#') => self.start_fragment(),
            _ => {}
        }
    }

    pub(super) fn opaque_path(&mut self, c: Option<char>) {
        let encoded_space = self.remaining_starts_with('?') || self.remaining_starts_with('#');
        match c {
            Some('?') => self.start_query(),
            Some('#') => self.start_fragment(),
            Some(c) => {
                if let Path::Opaque(path) = &mut self.url.path {
                    if c == ' ' && encoded_space {
                        path.push_str("%20");
                    } else {
                        percent::encode_char(path, c, EncodeSet::C0_CONTROL);
                    }
                }
            }
            None => {}
        }
    }

    pub(super) fn query(&mut self, c: Option<char>) {
        let set = if self.url.is_special() {
            EncodeSet::SPECIAL_QUERY
        } else {
            EncodeSet::QUERY
        };
        match c {
            Some('#') if self.over.is_none() => self.start_fragment(),
            Some(c) => {
                let query = self.url.query.get_or_insert_default();
                percent::encode_char(query, c, set);
            }
            None => {}
        }
    }
}
