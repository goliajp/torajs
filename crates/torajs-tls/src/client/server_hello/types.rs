//! The parsed forms of the server's reply: [`ServerHello`],
//! [`HelloRetryRequest`] and the [`KeyShare`] a `ServerHello` carries.

use crate::cipher_suite::CipherSuite;
use crate::client::RANDOM_LEN;
use crate::registry::NamedGroup;

/// A server's key share (§4.2.8): a group and its public value, as
/// received. The value is checked when the client computes the shared
/// secret, by [`ClientHello::agree`](crate::client::ClientHello::agree).
///
/// ```
/// use torajs_tls::NamedGroup;
/// # use torajs_tls::Error;
/// # use torajs_tls::client::ServerHelloMessage;
/// # // a ServerHello for TLS_AES_128_GCM_SHA256 with an X25519 key share
/// # let mut message = vec![2, 0, 0, 0, 0x03, 0x03];
/// # message.extend_from_slice(&[0x5a; 32]); // random
/// # message.extend_from_slice(&[0, 0x13, 0x01, 0]); // no session id, suite, compression
/// # let exts = [0, 0x2b, 0, 2, 0x03, 0x04, 0, 0x33, 0, 36, 0, 0x1d, 0, 32];
/// # message.extend_from_slice(&[0, (exts.len() + 32) as u8]);
/// # message.extend_from_slice(&exts);
/// # message.extend_from_slice(&[9; 32]); // the server's X25519 public key
/// # message[3] = (message.len() - 4) as u8;
/// let ServerHelloMessage::ServerHello(server_hello) = ServerHelloMessage::parse(&message)? else {
///     return Err(Error::UnexpectedMessage);
/// };
/// let share = server_hello.key_share();
/// assert_eq!(share.group(), NamedGroup::X25519);
/// assert_eq!(share.key_exchange(), &[9; 32]);
/// # Ok::<(), Error>(())
/// ```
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

    /// The public value: 32 bytes for X25519, a SEC1 point for P-256 and
    /// P-384.
    #[must_use]
    pub const fn key_exchange(&self) -> &'a [u8] {
        self.key_exchange
    }
}

/// A `ServerHello` that negotiates TLS 1.3 (§4.1.3), borrowed from the
/// received message. Public data.
///
/// ```
/// use torajs_tls::CipherSuite;
/// # use torajs_tls::Error;
/// # use torajs_tls::client::ServerHelloMessage;
/// # // a ServerHello for TLS_AES_128_GCM_SHA256 with an X25519 key share
/// # let mut message = vec![2, 0, 0, 0, 0x03, 0x03];
/// # message.extend_from_slice(&[0x5a; 32]); // random
/// # message.extend_from_slice(&[0, 0x13, 0x01, 0]); // no session id, suite, compression
/// # let exts = [0, 0x2b, 0, 2, 0x03, 0x04, 0, 0x33, 0, 36, 0, 0x1d, 0, 32];
/// # message.extend_from_slice(&[0, (exts.len() + 32) as u8]);
/// # message.extend_from_slice(&exts);
/// # message.extend_from_slice(&[9; 32]); // the server's X25519 public key
/// # message[3] = (message.len() - 4) as u8;
/// let ServerHelloMessage::ServerHello(server_hello) = ServerHelloMessage::parse(&message)? else {
///     return Err(Error::UnexpectedMessage);
/// };
/// assert_eq!(server_hello.random(), &[0x5a; 32]);
/// assert_eq!(server_hello.legacy_session_id_echo(), b"");
/// assert_eq!(server_hello.cipher_suite(), CipherSuite::Aes128GcmSha256);
/// # Ok::<(), Error>(())
/// ```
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
///
/// ```
/// use torajs_tls::{CipherSuite, Error, NamedGroup};
/// use torajs_tls::client::ServerHelloMessage;
///
/// // a HelloRetryRequest that asks for a P-256 share and a cookie echo
/// let mut request = vec![2, 0, 0, 0, 0x03, 0x03];
/// request.extend_from_slice(&[
///     0xcf, 0x21, 0xad, 0x74, 0xe5, 0x9a, 0x61, 0x11, 0xbe, 0x1d, 0x8c, 0x02, 0x1e, 0x65, 0xb8,
///     0x91, 0xc2, 0xa2, 0x11, 0x16, 0x7a, 0xbb, 0x8c, 0x5e, 0x07, 0x9e, 0x09, 0xe2, 0xc8, 0xa8,
///     0x33, 0x9c,
/// ]); // the Random of a HelloRetryRequest
/// request.extend_from_slice(&[0, 0x13, 0x01, 0]); // no session id, suite, compression
/// let exts = [
///     0, 0x2b, 0, 2, 0x03, 0x04, // supported_versions
///     0, 0x33, 0, 2, 0, 0x17, // key_share: secp256r1
///     0, 0x2c, 0, 6, 0, 4, b'c', b'o', b'o', b'k', // cookie
/// ];
/// request.extend_from_slice(&[0, exts.len() as u8]);
/// request.extend_from_slice(&exts);
/// request[3] = (request.len() - 4) as u8;
/// let ServerHelloMessage::HelloRetryRequest(retry) = ServerHelloMessage::parse(&request)? else {
///     return Err(Error::UnexpectedMessage);
/// };
/// assert_eq!(retry.legacy_session_id_echo(), b"");
/// assert_eq!(retry.cipher_suite(), CipherSuite::Aes128GcmSha256);
/// assert_eq!(retry.selected_group(), Some(NamedGroup::Secp256r1));
/// assert_eq!(retry.cookie(), Some(&b"cook"[..]));
/// # Ok::<(), Error>(())
/// ```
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
