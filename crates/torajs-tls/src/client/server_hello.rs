//! The server's reply to a `ClientHello`: a [`ServerHello`] (§4.1.3) or a
//! [`HelloRetryRequest`] (§4.1.4), which share one wire format.

mod types;
pub(crate) mod version;

pub use types::{HelloRetryRequest, KeyShare, ServerHello};

use crate::cipher_suite::CipherSuite;
use crate::codec::Reader;
use crate::error::Error;
use crate::registry::{NamedGroup, ProtocolVersion};

use super::{RANDOM_LEN, TLS13, ext};

/// `server_hello` (§4).
pub(crate) const SERVER_HELLO: u8 = 2;

/// The `Random` that marks a `HelloRetryRequest`: SHA-256 of
/// "HelloRetryRequest" (§4.1.3).
pub(crate) const HRR_RANDOM: [u8; RANDOM_LEN] = [
    0xcf, 0x21, 0xad, 0x74, 0xe5, 0x9a, 0x61, 0x11, 0xbe, 0x1d, 0x8c, 0x02, 0x1e, 0x65, 0xb8, 0x91,
    0xc2, 0xa2, 0x11, 0x16, 0x7a, 0xbb, 0x8c, 0x5e, 0x07, 0x9e, 0x09, 0xe2, 0xc8, 0xa8, 0x33, 0x9c,
];

/// The last eight bytes of a TLS 1.2 or earlier `ServerHello.random` from
/// a server that supports TLS 1.3 (§4.1.3): "DOWNGRD" and 0x01 for TLS
/// 1.2, 0x00 for earlier versions.
pub(crate) const DOWNGRADE_SENTINELS: [[u8; 8]; 2] = [*b"DOWNGRD\x01", *b"DOWNGRD\x00"];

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
///     return Err(torajs_tls::Error::UnexpectedMessage);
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

/// The fields of the message body, before any is checked.
pub(crate) struct Fields<'a> {
    pub(crate) random: &'a [u8; RANDOM_LEN],
    pub(crate) session_id_echo: &'a [u8],
    pub(crate) suite_code: u16,
    pub(crate) compression: u8,
    pub(crate) extensions: &'a [u8],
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
    ///   sentinel. This function does not know whether a
    ///   `HelloRetryRequest` came first, so it cannot tell that case
    ///   apart: there the server changed the version the request selected,
    ///   which §4.1.4 answers with `illegal_parameter`, and a caller
    ///   driving the handshake itself reports [`Error::IllegalParameter`]
    ///   instead, as [`Connection`](super::Connection) does.
    /// - [`Error::IllegalParameter`]: `supported_versions` names a version
    ///   other than TLS 1.3, the compression method is not 0, the cipher
    ///   suite or group is one this crate never offers or a TLS 1.2 suite,
    ///   an extension
    ///   appears twice, or an extension defined for other messages appears
    ///   (`cookie` in a `ServerHello`, or `server_name`,
    ///   `supported_groups`, `signature_algorithms`, ALPN or
    ///   `record_size_limit` in either).
    /// - [`Error::UnsupportedExtension`]: any other extension, including
    ///   `pre_shared_key`, which this crate never offers.
    /// - [`Error::MissingExtension`]: a `ServerHello` without `key_share`.
    pub fn parse(message: &'a [u8]) -> Result<Self, Error> {
        let fields = Fields::read(message)?;
        let retry = *fields.random == HRR_RANDOM;
        let exts = Extensions::read(fields.extensions, retry)?;
        check_version(fields.random, retry, exts.supported_versions)?;
        if fields.compression != 0 {
            return Err(Error::IllegalParameter);
        }
        if let Some(error) = exts.refused {
            return Err(error);
        }
        let cipher_suite = CipherSuite::from_code(fields.suite_code)
            .filter(|s| matches!(s.version(), ProtocolVersion::Tls13))
            .ok_or(Error::IllegalParameter)?;

        if retry {
            return Ok(ServerHelloMessage::HelloRetryRequest(HelloRetryRequest {
                session_id_echo: fields.session_id_echo,
                cipher_suite,
                selected_group: exts.key_share.map(read_selected_group).transpose()?,
                cookie: exts.cookie.map(read_cookie).transpose()?,
            }));
        }
        let key_share = read_key_share(exts.key_share.ok_or(Error::MissingExtension)?)?;
        Ok(ServerHelloMessage::ServerHello(ServerHello {
            random: fields.random,
            session_id_echo: fields.session_id_echo,
            cipher_suite,
            key_share,
        }))
    }
}

impl<'a> Fields<'a> {
    pub(crate) fn read(message: &'a [u8]) -> Result<Self, Error> {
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
        let extensions = if r.is_empty() {
            &[][..]
        } else {
            r.read_u16_prefixed()?
        };
        r.finish()?;
        Ok(Fields {
            random,
            session_id_echo,
            suite_code,
            compression,
            extensions,
        })
    }
}

/// The version the server chose (§4.1.3, §4.2.1): TLS 1.3 named in
/// `supported_versions`, which `legacy_version` cannot override.
fn check_version(
    random: &[u8; RANDOM_LEN],
    retry: bool,
    supported_versions: Option<&[u8]>,
) -> Result<(), Error> {
    let Some(versions) = supported_versions else {
        let tail = &random[RANDOM_LEN - 8..];
        if !retry && DOWNGRADE_SENTINELS.iter().any(|s| s[..] == *tail) {
            return Err(Error::Downgrade);
        }
        return Err(Error::ProtocolVersion);
    };
    let mut v = Reader::new(versions);
    let version = v.read_u16()?;
    v.finish()?;
    if version == TLS13 {
        Ok(())
    } else {
        Err(Error::IllegalParameter)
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
                // §4.2: an extension this crate knows, in a message it is
                // not defined for, is an illegal_parameter. That rule
                // comes before the one for answers to extensions never
                // sent, so a cookie in a ServerHello, or server_name or
                // ALPN when the client sent neither, is refused here too
                ext::SERVER_NAME
                | ext::SUPPORTED_GROUPS
                | ext::SIGNATURE_ALGORITHMS
                | ext::ALPN
                | ext::RECORD_SIZE_LIMIT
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
