//! The server's reply to a `ClientHello`: a [`ServerHello`] (§4.1.3) or a
//! [`HelloRetryRequest`] (§4.1.4), which share one wire format.

use crate::cipher_suite::CipherSuite;
use crate::codec::Reader;
use crate::error::Error;
use crate::registry::NamedGroup;

use super::{RANDOM_LEN, TLS13, ext};

/// `server_hello` (§4).
const SERVER_HELLO: u8 = 2;

/// The `Random` that marks a `HelloRetryRequest`: SHA-256 of
/// "HelloRetryRequest" (§4.1.3).
const HRR_RANDOM: [u8; RANDOM_LEN] = [
    0xcf, 0x21, 0xad, 0x74, 0xe5, 0x9a, 0x61, 0x11, 0xbe, 0x1d, 0x8c, 0x02, 0x1e, 0x65, 0xb8, 0x91,
    0xc2, 0xa2, 0x11, 0x16, 0x7a, 0xbb, 0x8c, 0x5e, 0x07, 0x9e, 0x09, 0xe2, 0xc8, 0xa8, 0x33, 0x9c,
];

/// The last eight bytes of a TLS 1.2 or earlier `ServerHello.random` from
/// a server that supports TLS 1.3 (§4.1.3): "DOWNGRD" and 0x01 for TLS
/// 1.2, 0x00 for earlier versions.
const DOWNGRADE_SENTINELS: [[u8; 8]; 2] = [*b"DOWNGRD\x01", *b"DOWNGRD\x00"];

/// A server's key share (§4.2.8): a group and its public value, as
/// received. The value is checked when the client computes the shared
/// secret, by [`ClientHello::agree`](super::ClientHello::agree).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct KeyShare<'a> {
    group: NamedGroup,
    key_exchange: &'a [u8],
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
    random: &'a [u8; RANDOM_LEN],
    session_id_echo: &'a [u8],
    cipher_suite: CipherSuite,
    key_share: KeyShare<'a>,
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
    session_id_echo: &'a [u8],
    cipher_suite: CipherSuite,
    selected_group: Option<NamedGroup>,
    cookie: Option<&'a [u8]>,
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

/// A message of type `server_hello`: a [`ServerHello`] or a
/// [`HelloRetryRequest`], told apart by the `Random` (§4.1.3).
///
/// ```
/// use torajs_tls::NamedGroup;
/// use torajs_tls::client::ServerHelloMessage;
///
/// let mut message = vec![2, 0, 0, 0, 0x03, 0x03];
/// message.extend_from_slice(&[0x5a; 32]); // random
/// message.extend_from_slice(&[0, 0x13, 0x01, 0]); // no session id, suite, compression
/// let exts = [0, 0x2b, 0, 2, 0x03, 0x04, 0, 0x33, 0, 36, 0, 0x1d, 0, 32];
/// message.extend_from_slice(&[0, (exts.len() + 32) as u8]);
/// message.extend_from_slice(&exts);
/// message.extend_from_slice(&[9; 32]); // the server's X25519 public key
/// message[3] = (message.len() - 4) as u8;
///
/// let ServerHelloMessage::ServerHello(sh) = ServerHelloMessage::parse(&message)? else {
///     panic!("not a retry request");
/// };
/// assert_eq!(sh.key_share().group(), NamedGroup::X25519);
/// # Ok::<(), torajs_tls::Error>(())
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ServerHelloMessage<'a> {
    /// A `ServerHello`.
    ServerHello(ServerHello<'a>),
    /// A `HelloRetryRequest`.
    HelloRetryRequest(HelloRetryRequest<'a>),
}

/// The extensions of the reply this crate reads; the others are refused.
#[derive(Default)]
struct Extensions<'a> {
    supported_versions: Option<&'a [u8]>,
    key_share: Option<&'a [u8]>,
    cookie: Option<&'a [u8]>,
    /// The first reason to refuse the message for its extensions.
    refused: Option<Error>,
}

impl<'a> ServerHelloMessage<'a> {
    /// Parses a handshake message (four-byte header included) and checks
    /// what can be checked without the `ClientHello`: the version, the
    /// compression method, and which extensions appear.
    ///
    /// The checks against what the client sent (session id, cipher suite,
    /// groups) are made by [`ClientHello::agree`](super::ClientHello::agree)
    /// and [`ClientHello::retry`](super::ClientHello::retry).
    ///
    /// # Errors
    ///
    /// - [`Error::UnexpectedMessage`]: the message is not a `server_hello`.
    /// - [`Error::DecodeError`]: the message is truncated, has bytes left
    ///   over, or a field outside its length bounds.
    /// - [`Error::Downgrade`], then [`Error::ProtocolVersion`]: there is no
    ///   `supported_versions` extension, so the server chose TLS 1.2 or
    ///   earlier; the first when its `Random` carries the downgrade
    ///   sentinel.
    /// - [`Error::IllegalParameter`]: `supported_versions` names a version
    ///   other than TLS 1.3, the compression method is not 0, the cipher suite or group is one this
    ///   crate never offers, an extension appears twice, or an extension
    ///   the client sends appears where it does not belong (`cookie` in a
    ///   `ServerHello`, or `server_name`, `supported_groups`,
    ///   `signature_algorithms` or ALPN in either).
    /// - [`Error::UnsupportedExtension`]: any other extension, including
    ///   `pre_shared_key`, which this crate never offers.
    /// - [`Error::MissingExtension`]: a `ServerHello` without `key_share`.
    pub fn parse(message: &'a [u8]) -> Result<Self, Error> {
        let mut r = Reader::new(message);
        if r.read_u8()? != SERVER_HELLO {
            return Err(Error::UnexpectedMessage);
        }
        let body = r.read_u24_prefixed()?;
        r.finish()?;

        let mut r = Reader::new(body);
        // §4.2.1: with supported_versions present the client ignores this
        r.read_u16()?;
        let random = r.read_array::<RANDOM_LEN>()?;
        let session_id_echo = r.read_u8_prefixed()?;
        if session_id_echo.len() > RANDOM_LEN {
            return Err(Error::DecodeError);
        }
        let suite_code = r.read_u16()?;
        let compression = r.read_u8()?;
        // a TLS 1.2 ServerHello may end before the extensions
        let ext_block = if r.is_empty() {
            &[][..]
        } else {
            r.read_u16_prefixed()?
        };
        r.finish()?;

        let retry = *random == HRR_RANDOM;
        let exts = Extensions::read(ext_block, retry)?;
        let Some(versions) = exts.supported_versions else {
            let tail = &random[RANDOM_LEN - 8..];
            if !retry && DOWNGRADE_SENTINELS.iter().any(|s| s[..] == *tail) {
                return Err(Error::Downgrade);
            }
            return Err(Error::ProtocolVersion);
        };
        let mut v = Reader::new(versions);
        let version = v.read_u16()?;
        v.finish()?;
        if version != TLS13 || compression != 0 {
            return Err(Error::IllegalParameter);
        }
        if let Some(error) = exts.refused {
            return Err(error);
        }
        let cipher_suite = CipherSuite::from_code(suite_code).ok_or(Error::IllegalParameter)?;

        if retry {
            let selected_group = exts.key_share.map(read_selected_group).transpose()?;
            let cookie = exts.cookie.map(read_cookie).transpose()?;
            return Ok(ServerHelloMessage::HelloRetryRequest(HelloRetryRequest {
                session_id_echo,
                cipher_suite,
                selected_group,
                cookie,
            }));
        }
        let key_share = read_key_share(exts.key_share.ok_or(Error::MissingExtension)?)?;
        Ok(ServerHelloMessage::ServerHello(ServerHello {
            random,
            session_id_echo,
            cipher_suite,
            key_share,
        }))
    }
}

impl<'a> Extensions<'a> {
    /// Splits the extension block. An extension this message may not
    /// carry, or one listed twice, is recorded in `refused` rather than
    /// returned at once: a `ServerHello` without `supported_versions` is
    /// from an older version of the protocol, whose extensions are not
    /// judged by these rules, and is refused for its version first.
    fn read(block: &'a [u8], retry: bool) -> Result<Self, Error> {
        let mut exts = Extensions::default();
        let mut r = Reader::new(block);
        while !r.is_empty() {
            let extension_type = r.read_u16()?;
            let data = r.read_u16_prefixed()?;
            let slot = match extension_type {
                ext::SUPPORTED_VERSIONS => &mut exts.supported_versions,
                ext::KEY_SHARE => &mut exts.key_share,
                ext::COOKIE if retry => &mut exts.cookie,
                // sent by the client, but not answered in this message
                ext::SERVER_NAME
                | ext::SUPPORTED_GROUPS
                | ext::SIGNATURE_ALGORITHMS
                | ext::ALPN
                | ext::COOKIE => {
                    exts.refuse(Error::IllegalParameter);
                    continue;
                }
                // never sent by the client, pre_shared_key included
                _ => {
                    exts.refuse(Error::UnsupportedExtension);
                    continue;
                }
            };
            if slot.replace(data).is_some() {
                exts.refuse(Error::IllegalParameter);
            }
        }
        Ok(exts)
    }

    fn refuse(&mut self, error: Error) {
        self.refused.get_or_insert(error);
    }
}

/// `KeyShareEntry` of a `ServerHello` (§4.2.8).
fn read_key_share(data: &[u8]) -> Result<KeyShare<'_>, Error> {
    let mut r = Reader::new(data);
    let code = r.read_u16()?;
    let key_exchange = r.read_u16_prefixed()?;
    r.finish()?;
    if key_exchange.is_empty() {
        return Err(Error::DecodeError);
    }
    let group = NamedGroup::from_code(code).ok_or(Error::IllegalParameter)?;
    Ok(KeyShare {
        group,
        key_exchange,
    })
}

/// `KeyShareHelloRetryRequest.selected_group` (§4.2.8).
fn read_selected_group(data: &[u8]) -> Result<NamedGroup, Error> {
    let mut r = Reader::new(data);
    let code = r.read_u16()?;
    r.finish()?;
    NamedGroup::from_code(code).ok_or(Error::IllegalParameter)
}

/// `Cookie` (§4.2.2): `opaque cookie<1..2^16-1>`.
fn read_cookie(data: &[u8]) -> Result<&[u8], Error> {
    let mut r = Reader::new(data);
    let cookie = r.read_u16_prefixed()?;
    r.finish()?;
    if cookie.is_empty() {
        return Err(Error::DecodeError);
    }
    Ok(cookie)
}
