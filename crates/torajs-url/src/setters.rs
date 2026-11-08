//! The setters of [`Url`], each what assigning the `URL` interface's
//! attribute of the same name does (URL Standard §6.1): the basic URL
//! parser runs over the URL with the attribute's state override.
//!
//! Like the interface, a setter ignores a value it cannot use, leaving
//! the URL unchanged, or with what the parser set before it stopped
//! (`host = "example.com:65536"` sets the host and keeps the port).
//! Only [`Url::set_href`] reports an invalid value. [`Url::set_host`]
//! and [`Url::set_hostname`] report a host that needs UTS #46
//! processing, whose result is undecided.

use alloc::string::String;
use alloc::vec::Vec;

use crate::parser::{self, Override};
use crate::percent::{self, EncodeSet};
use crate::serialize::{Path, Record};
use crate::{ParseError, Url};

impl Url {
    /// Replaces the URL with `value` parsed on its own; `URL.href = value`.
    ///
    /// # Errors
    ///
    /// Any error of [`Url::parse`]; the URL is then unchanged.
    ///
    /// ```
    /// use torajs_url::Url;
    ///
    /// let mut url = Url::parse("https://example.com/", None)?;
    /// url.set_href("http://a/b")?;
    /// assert_eq!(url.href(), "http://a/b");
    /// assert!(url.set_href("not a url").is_err());
    /// assert_eq!(url.href(), "http://a/b");
    /// # Ok::<(), torajs_url::ParseError>(())
    /// ```
    pub fn set_href(&mut self, value: &str) -> Result<(), ParseError> {
        *self = Url::parse(value, None)?;
        Ok(())
    }

    /// Sets the scheme from `value`, which may end in `:`;
    /// `URL.protocol = value`. A special scheme is not changed to a
    /// non-special one or the other way round.
    ///
    /// ```
    /// use torajs_url::Url;
    ///
    /// let mut url = Url::parse("http://example.com:443/", None)?;
    /// url.set_protocol("https");
    /// assert_eq!(url.href(), "https://example.com/");
    /// url.set_protocol("foo:");
    /// assert_eq!(url.protocol(), "https:");
    /// # Ok::<(), torajs_url::ParseError>(())
    /// ```
    pub fn set_protocol(&mut self, value: &str) {
        let mut input = String::with_capacity(value.len() + 1);
        input.push_str(value);
        input.push(':');
        let _ = self.reparse(&input, Override::SchemeStart);
    }

    /// Sets the username, percent-encoded; `URL.username = value`. A URL
    /// without a host, with the empty host or with the `file` scheme
    /// has no username to set.
    ///
    /// ```
    /// use torajs_url::Url;
    ///
    /// let mut url = Url::parse("https://example.com/", None)?;
    /// url.set_username("a b");
    /// assert_eq!(url.href(), "https://a%20b@example.com/");
    /// # Ok::<(), torajs_url::ParseError>(())
    /// ```
    pub fn set_username(&mut self, value: &str) {
        self.set_credential(value, false);
    }

    /// Sets the password, percent-encoded; `URL.password = value`, with
    /// the same exceptions as [`Url::set_username`].
    ///
    /// ```
    /// use torajs_url::Url;
    ///
    /// let mut url = Url::parse("https://u@example.com/", None)?;
    /// url.set_password("p:w");
    /// assert_eq!(url.href(), "https://u:p%3Aw@example.com/");
    /// # Ok::<(), torajs_url::ParseError>(())
    /// ```
    pub fn set_password(&mut self, value: &str) {
        self.set_credential(value, true);
    }

    /// Sets the host and, after a `:`, the port; `URL.host = value`. A
    /// URL with an opaque path keeps its host.
    ///
    /// # Errors
    ///
    /// [`ParseError::IdnaUnsupported`] when the new host needs UTS #46
    /// processing: what the interface does is undecided, and the URL is
    /// unchanged. No other error is returned.
    ///
    /// ```
    /// use torajs_url::Url;
    ///
    /// let mut url = Url::parse("https://example.com/a", None)?;
    /// url.set_host("example.org:8080")?;
    /// assert_eq!(url.href(), "https://example.org:8080/a");
    /// url.set_host("")?;
    /// assert_eq!(url.host(), "example.org:8080");
    /// # Ok::<(), torajs_url::ParseError>(())
    /// ```
    pub fn set_host(&mut self, value: &str) -> Result<(), ParseError> {
        self.set_host_with(value, Override::Host)
    }

    /// Sets the host, keeping the port; `URL.hostname = value`. A value
    /// with a `:` outside brackets is ignored.
    ///
    /// # Errors
    ///
    /// As for [`Url::set_host`].
    ///
    /// ```
    /// use torajs_url::Url;
    ///
    /// let mut url = Url::parse("https://example.com:8080/", None)?;
    /// url.set_hostname("[::1]")?;
    /// assert_eq!(url.href(), "https://[::1]:8080/");
    /// # Ok::<(), torajs_url::ParseError>(())
    /// ```
    pub fn set_hostname(&mut self, value: &str) -> Result<(), ParseError> {
        self.set_host_with(value, Override::Hostname)
    }

    /// Sets the port from the leading digits of `value`, or removes it
    /// for `""`; `URL.port = value`, with the same exceptions as
    /// [`Url::set_username`].
    ///
    /// ```
    /// use torajs_url::Url;
    ///
    /// let mut url = Url::parse("https://example.com/", None)?;
    /// url.set_port("8080x");
    /// assert_eq!(url.port(), "8080");
    /// url.set_port("443");
    /// assert_eq!(url.href(), "https://example.com/");
    /// # Ok::<(), torajs_url::ParseError>(())
    /// ```
    pub fn set_port(&mut self, value: &str) {
        if !self.can_have_credentials_or_port() {
            return;
        }
        if value.is_empty() {
            let mut record = Record::from_url(self);
            record.port = None;
            *self = record.into_url();
        } else {
            let _ = self.reparse(value, Override::Port);
        }
    }

    /// Replaces the path; `URL.pathname = value`. A URL with an opaque
    /// path keeps it.
    ///
    /// ```
    /// use torajs_url::Url;
    ///
    /// let mut url = Url::parse("https://example.com/a?q", None)?;
    /// url.set_pathname("b/../c d");
    /// assert_eq!(url.href(), "https://example.com/c%20d?q");
    /// # Ok::<(), torajs_url::ParseError>(())
    /// ```
    pub fn set_pathname(&mut self, value: &str) {
        if self.opaque_path {
            return;
        }
        let mut record = Record::from_url(self);
        record.path = Path::List(Vec::new());
        let _ = parser::parse_override(value, &mut record, Override::PathStart);
        *self = record.into_url();
    }

    /// Replaces the query with `value` less one leading `?`, or removes
    /// it for `""`; `URL.search = value`.
    ///
    /// ```
    /// use torajs_url::Url;
    ///
    /// let mut url = Url::parse("https://example.com/#f", None)?;
    /// url.set_search("?a b");
    /// assert_eq!(url.href(), "https://example.com/?a%20b#f");
    /// # Ok::<(), torajs_url::ParseError>(())
    /// ```
    pub fn set_search(&mut self, value: &str) {
        let mut record = Record::from_url(self);
        if value.is_empty() {
            record.query = None;
        } else {
            record.query = Some(String::new());
            let input = value.strip_prefix('?').unwrap_or(value);
            let _ = parser::parse_override(input, &mut record, Override::Query);
        }
        *self = record.into_url();
    }

    /// Replaces the query with `query` as it is, or removes it for
    /// `""`: what a change to the `URLSearchParams` of the URL does, with
    /// `query` the serialization of its name-value pairs
    /// ([`crate::form::serialize`]).
    ///
    /// ```
    /// use torajs_url::{Url, form};
    ///
    /// let mut url = Url::parse("https://example.com/?x#f", None)?;
    /// url.set_query_serialized(&form::serialize([("a", "b c")]));
    /// assert_eq!(url.href(), "https://example.com/?a=b+c#f");
    /// url.set_query_serialized("");
    /// assert_eq!(url.href(), "https://example.com/#f");
    /// # Ok::<(), torajs_url::ParseError>(())
    /// ```
    pub fn set_query_serialized(&mut self, query: &str) {
        let mut record = Record::from_url(self);
        record.query = (!query.is_empty()).then(|| query.into());
        *self = record.into_url();
    }

    /// Replaces the fragment with `value` less one leading `#`, or
    /// removes it for `""`; `URL.hash = value`.
    ///
    /// ```
    /// use torajs_url::Url;
    ///
    /// let mut url = Url::parse("https://example.com/?q", None)?;
    /// url.set_hash("top");
    /// assert_eq!(url.href(), "https://example.com/?q#top");
    /// # Ok::<(), torajs_url::ParseError>(())
    /// ```
    pub fn set_hash(&mut self, value: &str) {
        let mut record = Record::from_url(self);
        if value.is_empty() {
            record.fragment = None;
        } else {
            record.fragment = Some(String::new());
            let input = value.strip_prefix('#').unwrap_or(value);
            let _ = parser::parse_override(input, &mut record, Override::Fragment);
        }
        *self = record.into_url();
    }

    /// Whether the URL has a host other than the empty host and a scheme
    /// other than `file`: only then has it a username, password or port
    /// to set.
    fn can_have_credentials_or_port(&self) -> bool {
        self.has_host && self.host_start != self.host_end && self.scheme() != "file"
    }

    fn set_credential(&mut self, value: &str, password: bool) {
        if !self.can_have_credentials_or_port() {
            return;
        }
        let mut record = Record::from_url(self);
        let target = if password {
            &mut record.password
        } else {
            &mut record.username
        };
        target.clear();
        percent::encode_str(target, value, EncodeSet::USERINFO);
        *self = record.into_url();
    }

    fn set_host_with(&mut self, value: &str, over: Override) -> Result<(), ParseError> {
        if self.opaque_path {
            return Ok(());
        }
        match self.reparse(value, over) {
            Err(ParseError::IdnaUnsupported) => Err(ParseError::IdnaUnsupported),
            _ => Ok(()),
        }
    }

    /// Runs the parser over the URL from the state `over`, keeping what it
    /// set also when it fails.
    fn reparse(&mut self, input: &str, over: Override) -> Result<(), ParseError> {
        let mut record = Record::from_url(self);
        let result = parser::parse_override(input, &mut record, over);
        *self = record.into_url();
        result
    }
}
