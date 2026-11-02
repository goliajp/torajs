//! The parsed forms of the server's reply: [`ServerHello`],
//! [`HelloRetryRequest`] and the [`KeyShare`] a `ServerHello` carries.

use crate::cipher_suite::CipherSuite;
use crate::client::RANDOM_LEN;
use crate::registry::NamedGroup;

/// A server's key share (§4.2.8): a group and its public value, as
/// received. The value is checked when the client computes the shared
/// secret, by [`ClientHello::agree`](crate::client::ClientHello::agree).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct KeyShare<'a> {
    pub(super) group: NamedGroup,
    pub(super) key_exchange: &'a [u8],
}

impl<'a> KeyShare<'a> {
    /// The group.
    #[must_use]
    pub const fn group(&self) -> NamedGroup {
        self.group
    }

    /// The public value: 32 bytes for X25519, a SEC1 point for P-256.
    #[must_use]
    pub const fn key_exchange(&self) -> &'a [u8] {
        self.key_exchange
    }
}

/// A `ServerHello` that negotiates TLS 1.3 (§4.1.3), borrowed from the
/// received message. Public data.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ServerHello<'a> {
    pub(super) random: &'a [u8; RANDOM_LEN],
    pub(super) session_id_echo: &'a [u8],
    pub(super) cipher_suite: CipherSuite,
    pub(super) key_share: KeyShare<'a>,
}

impl<'a> ServerHello<'a> {
    /// The server's `Random`.
    #[must_use]
    pub const fn random(&self) -> &'a [u8; RANDOM_LEN] {
        self.random
    }

    /// `legacy_session_id_echo`.
    #[must_use]
    pub const fn legacy_session_id_echo(&self) -> &'a [u8] {
        self.session_id_echo
    }

    /// The cipher suite the server chose.
    #[must_use]
    pub const fn cipher_suite(&self) -> CipherSuite {
        self.cipher_suite
    }

    /// The server's key share.
    #[must_use]
    pub const fn key_share(&self) -> KeyShare<'a> {
        self.key_share
    }
}

/// A `HelloRetryRequest` (§4.1.4), borrowed from the received message.
/// Public data.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct HelloRetryRequest<'a> {
    pub(super) session_id_echo: &'a [u8],
    pub(super) cipher_suite: CipherSuite,
    pub(super) selected_group: Option<NamedGroup>,
    pub(super) cookie: Option<&'a [u8]>,
}

impl<'a> HelloRetryRequest<'a> {
    /// `legacy_session_id_echo`.
    #[must_use]
    pub const fn legacy_session_id_echo(&self) -> &'a [u8] {
        self.session_id_echo
    }

    /// The cipher suite the server chose.
    #[must_use]
    pub const fn cipher_suite(&self) -> CipherSuite {
        self.cipher_suite
    }

    /// The group the server asks a key share in, when the request has a
    /// `key_share` extension.
    #[must_use]
    pub const fn selected_group(&self) -> Option<NamedGroup> {
        self.selected_group
    }

    /// The `cookie` to echo in the second `ClientHello`, if any.
    #[must_use]
    pub const fn cookie(&self) -> Option<&'a [u8]> {
        self.cookie
    }
}
