//! The getters of [`Url`], each a slice of the serialization; the ones
//! named after an attribute of the `URL` interface return what it returns.

use alloc::string::String;

use crate::Url;

impl Url {
    /// The serialization of the URL; `URL.href`.
    ///
    /// ```
    /// # use torajs_url::Url;
    /// assert_eq!(Url::parse("http://example.com", None)?.href(), "http://example.com/");
    /// # Ok::<(), torajs_url::ParseError>(())
    /// ```
    pub fn href(&self) -> &str {
        &self.serialization
    }

    /// Consumes the URL and returns its serialization.
    ///
    /// ```
    /// # use torajs_url::Url;
    /// let url = Url::parse("http://example.com", None)?;
    /// assert_eq!(url.into_string(), "http://example.com/");
    /// # Ok::<(), torajs_url::ParseError>(())
    /// ```
    pub fn into_string(self) -> String {
        self.serialization
    }

    /// The scheme, without the trailing `:`; always ASCII lowercase.
    ///
    /// ```
    /// # use torajs_url::Url;
    /// assert_eq!(Url::parse("HTTP://example.com", None)?.scheme(), "http");
    /// # Ok::<(), torajs_url::ParseError>(())
    /// ```
    pub fn scheme(&self) -> &str {
        &self.serialization[..self.scheme_end]
    }

    /// The scheme followed by `:`; `URL.protocol`.
    ///
    /// ```
    /// # use torajs_url::Url;
    /// assert_eq!(Url::parse("HTTP://example.com", None)?.protocol(), "http:");
    /// # Ok::<(), torajs_url::ParseError>(())
    /// ```
    pub fn protocol(&self) -> &str {
        &self.serialization[..=self.scheme_end]
    }

    /// The username, percent-encoded; empty if there is none.
    /// `URL.username`.
    ///
    /// ```
    /// # use torajs_url::Url;
    /// assert_eq!(Url::parse("https://a b:pw@example.com/", None)?.username(), "a%20b");
    /// # Ok::<(), torajs_url::ParseError>(())
    /// ```
    pub fn username(&self) -> &str {
        if self.has_host {
            &self.serialization[self.scheme_end + 3..self.username_end]
        } else {
            ""
        }
    }

    /// The password, percent-encoded; empty if there is none.
    /// `URL.password`.
    ///
    /// ```
    /// # use torajs_url::Url;
    /// assert_eq!(Url::parse("https://user:pw@example.com/", None)?.password(), "pw");
    /// # Ok::<(), torajs_url::ParseError>(())
    /// ```
    pub fn password(&self) -> &str {
        // a password sits between `:` and `@`; a username alone ends at `@`
        if self.has_host && self.username_end + 1 < self.host_start {
            &self.serialization[self.username_end + 1..self.host_start - 1]
        } else {
            ""
        }
    }

    /// The host and, if the URL has one, `:` and the port; empty if the
    /// URL has no host. `URL.host`.
    ///
    /// ```
    /// # use torajs_url::Url;
    /// assert_eq!(Url::parse("https://example.com:8080/", None)?.host(), "example.com:8080");
    /// # Ok::<(), torajs_url::ParseError>(())
    /// ```
    pub fn host(&self) -> &str {
        if self.has_host {
            &self.serialization[self.host_start..self.path_start]
        } else {
            ""
        }
    }

    /// The host's serialization; empty if the URL has no host.
    /// `URL.hostname`.
    ///
    /// ```
    /// # use torajs_url::Url;
    /// assert_eq!(Url::parse("https://example.com:8080/", None)?.hostname(), "example.com");
    /// # Ok::<(), torajs_url::ParseError>(())
    /// ```
    pub fn hostname(&self) -> &str {
        &self.serialization[self.host_start..self.host_end]
    }

    /// Whether the URL has a host, which may be the empty host.
    ///
    /// ```
    /// # use torajs_url::Url;
    /// assert!(Url::parse("file:///tmp", None)?.has_host());
    /// assert!(!Url::parse("mailto:a@example.com", None)?.has_host());
    /// # Ok::<(), torajs_url::ParseError>(())
    /// ```
    pub fn has_host(&self) -> bool {
        self.has_host
    }

    /// The port in decimal; empty if the URL has no port or the port is
    /// the scheme's default port. `URL.port`, which is a string; the
    /// number is [`Url::port_number`].
    ///
    /// ```
    /// # use torajs_url::Url;
    /// assert_eq!(Url::parse("https://example.com:8080/", None)?.port(), "8080");
    /// assert_eq!(Url::parse("https://example.com:443/", None)?.port(), "");
    /// # Ok::<(), torajs_url::ParseError>(())
    /// ```
    pub fn port(&self) -> &str {
        if self.port.is_some() {
            &self.serialization[self.host_end + 1..self.path_start]
        } else {
            ""
        }
    }

    /// The URL record's port: `None` when the URL has no port or the port
    /// is the scheme's default port. The `URL` interface has no numeric
    /// port; `URL.port` is this number in decimal, see [`Url::port`].
    ///
    /// ```
    /// # use torajs_url::Url;
    /// assert_eq!(Url::parse("https://example.com:8080/", None)?.port_number(), Some(8080));
    /// assert_eq!(Url::parse("https://example.com:443/", None)?.port_number(), None);
    /// # Ok::<(), torajs_url::ParseError>(())
    /// ```
    pub fn port_number(&self) -> Option<u16> {
        self.port
    }

    /// The path's serialization: `/`-joined segments, or the opaque path.
    /// `URL.pathname`.
    ///
    /// ```
    /// # use torajs_url::Url;
    /// assert_eq!(Url::parse("https://example.com/a/./b?q", None)?.pathname(), "/a/b");
    /// assert_eq!(Url::parse("mailto:a@example.com", None)?.pathname(), "a@example.com");
    /// # Ok::<(), torajs_url::ParseError>(())
    /// ```
    pub fn pathname(&self) -> &str {
        let end = self
            .query_start
            .or(self.fragment_start)
            .unwrap_or(self.serialization.len());
        &self.serialization[self.path_start..end]
    }

    /// Whether the path is opaque (the URL "cannot be a base").
    ///
    /// ```
    /// # use torajs_url::Url;
    /// assert!(Url::parse("mailto:a@example.com", None)?.has_opaque_path());
    /// assert!(!Url::parse("https://example.com/", None)?.has_opaque_path());
    /// # Ok::<(), torajs_url::ParseError>(())
    /// ```
    pub fn has_opaque_path(&self) -> bool {
        self.opaque_path
    }

    /// The query without the `?`, if the URL has one.
    ///
    /// ```
    /// # use torajs_url::Url;
    /// assert_eq!(Url::parse("https://example.com/?a=1", None)?.query(), Some("a=1"));
    /// assert_eq!(Url::parse("https://example.com/?", None)?.query(), Some(""));
    /// assert_eq!(Url::parse("https://example.com/", None)?.query(), None);
    /// # Ok::<(), torajs_url::ParseError>(())
    /// ```
    pub fn query(&self) -> Option<&str> {
        let start = self.query_start?;
        let end = self.fragment_start.unwrap_or(self.serialization.len());
        Some(&self.serialization[start + 1..end])
    }

    /// `?` and the query; empty if the query is absent or empty.
    /// `URL.search`.
    ///
    /// ```
    /// # use torajs_url::Url;
    /// assert_eq!(Url::parse("https://example.com/?a=1#f", None)?.search(), "?a=1");
    /// assert_eq!(Url::parse("https://example.com/?", None)?.search(), "");
    /// # Ok::<(), torajs_url::ParseError>(())
    /// ```
    pub fn search(&self) -> &str {
        match self.query_start {
            Some(start) if self.query() != Some("") => {
                let end = self.fragment_start.unwrap_or(self.serialization.len());
                &self.serialization[start..end]
            }
            _ => "",
        }
    }

    /// The fragment without the `#`, if the URL has one.
    ///
    /// ```
    /// # use torajs_url::Url;
    /// assert_eq!(Url::parse("https://example.com/#top", None)?.fragment(), Some("top"));
    /// assert_eq!(Url::parse("https://example.com/", None)?.fragment(), None);
    /// # Ok::<(), torajs_url::ParseError>(())
    /// ```
    pub fn fragment(&self) -> Option<&str> {
        Some(&self.serialization[self.fragment_start? + 1..])
    }

    /// `#` and the fragment; empty if the fragment is absent or empty.
    /// `URL.hash`.
    ///
    /// ```
    /// # use torajs_url::Url;
    /// assert_eq!(Url::parse("https://example.com/#top", None)?.hash(), "#top");
    /// assert_eq!(Url::parse("https://example.com/#", None)?.hash(), "");
    /// # Ok::<(), torajs_url::ParseError>(())
    /// ```
    pub fn hash(&self) -> &str {
        match self.fragment_start {
            Some(start) if start + 1 < self.serialization.len() => &self.serialization[start..],
            _ => "",
        }
    }
}
