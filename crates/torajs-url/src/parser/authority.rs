//! The authority, host and port states of the basic URL parser.

use core::mem;

use super::{Override, Parser, State};
use crate::ParseError;
use crate::host;
use crate::percent::{self, EncodeSet};
use crate::serialize::default_port;

impl Parser<'_> {
    pub(super) fn authority(&mut self, c: Option<char>) -> Result<(), ParseError> {
        if c == Some('@') {
            if self.at_sign_seen {
                self.buffer.insert_str(0, "%40");
            }
            self.at_sign_seen = true;
            for cp in mem::take(&mut self.buffer).chars() {
                if cp == ':' && !self.password_token_seen {
                    self.password_token_seen = true;
                    continue;
                }
                let target = if self.password_token_seen {
                    &mut self.url.password
                } else {
                    &mut self.url.username
                };
                percent::encode_char(target, cp, EncodeSet::USERINFO);
            }
        } else if self.ends_authority(c) {
            if self.at_sign_seen && self.buffer.is_empty() {
                return Err(ParseError::HostMissing);
            }
            // the buffer holds the input's code points as they were, so the
            // host starts the buffer's length in bytes before the pointer
            self.p -= self.buffer.len();
            self.back();
            self.buffer.clear();
            self.state = State::Host;
        } else if let Some(c) = c {
            self.buffer.push(c);
        }
        Ok(())
    }

    pub(super) fn host(&mut self, c: Option<char>) -> Result<(), ParseError> {
        let special = self.url.is_special();
        if self.over.is_some() && self.url.scheme == "file" {
            self.back();
            self.state = State::FileHost;
        } else if c == Some(':') && !self.inside_brackets {
            if self.buffer.is_empty() {
                return Err(ParseError::HostMissing);
            }
            if self.over == Some(Override::Hostname) {
                return Err(ParseError::InvalidPort);
            }
            self.url.host = Some(host::parse(&self.buffer, !special)?);
            self.buffer.clear();
            self.state = State::Port;
        } else if self.ends_authority(c) {
            self.back();
            if special && self.buffer.is_empty() {
                return Err(ParseError::HostMissing);
            }
            let url = &*self.url;
            let has_credentials = !url.username.is_empty() || !url.password.is_empty();
            if self.over.is_some()
                && self.buffer.is_empty()
                && (has_credentials || url.port.is_some())
            {
                self.done = true;
                return Ok(());
            }
            self.url.host = Some(host::parse(&self.buffer, !special)?);
            self.buffer.clear();
            self.state = State::PathStart;
            self.done = self.over.is_some();
        } else if let Some(c) = c {
            match c {
                '[' => self.inside_brackets = true,
                ']' => self.inside_brackets = false,
                _ => {}
            }
            self.buffer.push(c);
        }
        Ok(())
    }

    pub(super) fn port(&mut self, c: Option<char>) -> Result<(), ParseError> {
        if let Some(d) = c.filter(char::is_ascii_digit) {
            self.buffer.push(d);
        } else if self.ends_authority(c) || self.over.is_some() {
            if !self.buffer.is_empty() {
                let mut port: u32 = 0;
                for d in self.buffer.bytes() {
                    port = port * 10 + u32::from(d - b'0');
                    if port > 0xffff {
                        return Err(ParseError::InvalidPort);
                    }
                }
                let port = port as u16;
                self.url.port = (default_port(&self.url.scheme) != Some(port)).then_some(port);
                self.buffer.clear();
                if self.over.is_some() {
                    self.done = true;
                    return Ok(());
                }
            }
            if self.over.is_some() {
                return Err(ParseError::InvalidPort);
            }
            self.state = State::PathStart;
            self.back();
        } else {
            return Err(ParseError::InvalidPort);
        }
        Ok(())
    }
}
