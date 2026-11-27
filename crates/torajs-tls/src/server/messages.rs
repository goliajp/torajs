//! The messages a server writes: `ServerHello` and `HelloRetryRequest`
//! (§4.1.3, §4.1.4), `EncryptedExtensions` (§4.3.1),
//! `CertificateRequest` (§4.3.2), `Certificate` (§4.4.2),
//! `CertificateVerify` (§4.4.3) and `Finished` (§4.4.4).

use crate::cipher_suite::CipherSuite;
use crate::client::certificate::CERTIFICATE_REQUEST;
use crate::client::encrypted_extensions::ENCRYPTED_EXTENSIONS;
use crate::client::flight::FINISHED;
use crate::client::server_hello::{HRR_RANDOM, SERVER_HELLO};
use crate::client::{MAX_RECORD_SIZE_LIMIT, RANDOM_LEN, TLS12, TLS13, ext};
use crate::codec::Writer;
use crate::conn::cert_verify::CERTIFICATE_VERIFY;
use crate::conn::certificate::CERTIFICATE;
use crate::error::Error;
use crate::registry::{NamedGroup, SignatureScheme};

/// What a `ServerHello` or a `HelloRetryRequest` carries.
pub(super) struct Hello<'a> {
    /// The server's `Random`; `None` for a `HelloRetryRequest`.
    pub(super) random: Option<&'a [u8; RANDOM_LEN]>,
    pub(super) session_id: &'a [u8],
    pub(super) suite: CipherSuite,
    pub(super) group: NamedGroup,
    /// The server's key share; `None` for a `HelloRetryRequest`, whose
    /// `key_share` names the group alone.
    pub(super) public: Option<&'a [u8]>,
}

/// Writes a `ServerHello`, or a `HelloRetryRequest` when `hello.random`
/// is `None`: `supported_versions` and `key_share`, in that order.
pub(super) fn server_hello(w: &mut Writer<'_>, hello: &Hello<'_>) -> Result<(), Error> {
    w.put_u8(SERVER_HELLO)?;
    w.put_u24_prefixed(|w| {
        w.put_u16(TLS12)?;
        w.put_bytes(hello.random.unwrap_or(&HRR_RANDOM))?;
        w.put_u8_prefixed(|w| w.put_bytes(hello.session_id))?;
        w.put_u16(hello.suite.code())?;
        // legacy_compression_method
        w.put_u8(0)?;
        w.put_u16_prefixed(|w| {
            extension(w, ext::SUPPORTED_VERSIONS, |w| w.put_u16(TLS13))?;
            extension(w, ext::KEY_SHARE, |w| {
                w.put_u16(hello.group.code())?;
                match hello.public {
                    Some(public) => w.put_u16_prefixed(|w| w.put_bytes(public)),
                    None => Ok(()),
                }
            })
        })
    })
}

/// What `EncryptedExtensions` answers.
pub(super) struct Answers<'a> {
    /// The client sent a `server_name` the server read.
    pub(super) server_name: bool,
    pub(super) alpn: Option<&'a [u8]>,
    /// The client sent `record_size_limit`.
    pub(super) record_size_limit: bool,
    /// The server's groups, most preferred first, when the group agreed
    /// on is not the first of them.
    pub(super) groups: Option<&'a [NamedGroup]>,
}

/// Writes `EncryptedExtensions`: an empty `server_name` when the client
/// sent a name (RFC 6066 §3), `supported_groups` with all the server's
/// groups when it prefers another to the one agreed on (§4.2.7: it
/// SHOULD, so the client can send a share in it next time), the chosen
/// ALPN protocol, and the server's `record_size_limit` of 2^14 + 1 when
/// the client sent one (RFC 8449 §4: the server takes records of any
/// size).
pub(super) fn encrypted_extensions(w: &mut Writer<'_>, answers: &Answers<'_>) -> Result<(), Error> {
    w.put_u8(ENCRYPTED_EXTENSIONS)?;
    w.put_u24_prefixed(|w| {
        w.put_u16_prefixed(|w| {
            if answers.server_name {
                extension(w, ext::SERVER_NAME, |_| Ok(()))?;
            }
            if let Some(groups) = answers.groups {
                extension(w, ext::SUPPORTED_GROUPS, |w| {
                    w.put_u16_prefixed(|w| groups.iter().try_for_each(|g| w.put_u16(g.code())))
                })?;
            }
            if let Some(protocol) = answers.alpn {
                extension(w, ext::ALPN, |w| {
                    w.put_u16_prefixed(|w| w.put_u8_prefixed(|w| w.put_bytes(protocol)))
                })?;
            }
            if answers.record_size_limit {
                extension(w, ext::RECORD_SIZE_LIMIT, |w| {
                    w.put_u16(MAX_RECORD_SIZE_LIMIT)
                })?;
            }
            Ok(())
        })
    })
}

/// Writes a `CertificateRequest` during the handshake: an empty
/// `certificate_request_context` (§4.3.2), `signature_algorithms`
/// listing `schemes`, then `certificate_authorities` (§4.2.4) naming
/// `authorities` when there are any; the extension cannot carry an empty
/// list, so none is sent for one.
pub(super) fn certificate_request(
    w: &mut Writer<'_>,
    schemes: &[SignatureScheme],
    authorities: &[&[u8]],
) -> Result<(), Error> {
    w.put_u8(CERTIFICATE_REQUEST)?;
    w.put_u24_prefixed(|w| {
        w.put_u8_prefixed(|_| Ok(()))?;
        w.put_u16_prefixed(|w| {
            extension(w, ext::SIGNATURE_ALGORITHMS, |w| {
                w.put_u16_prefixed(|w| schemes.iter().try_for_each(|s| w.put_u16(s.code())))
            })?;
            if authorities.is_empty() {
                return Ok(());
            }
            extension(w, ext::CERTIFICATE_AUTHORITIES, |w| {
                w.put_u16_prefixed(|w| {
                    authorities
                        .iter()
                        .try_for_each(|name| w.put_u16_prefixed(|w| w.put_bytes(name)))
                })
            })
        })
    })
}

/// The length of the extension block of the `CertificateRequest`
/// [`certificate_request`] writes: `signature_algorithms`, a list of
/// two-byte code points, and `certificate_authorities` when
/// `authorities` is not empty. Saturates rather than wraps, so a caller
/// comparing it with a bound never sees a small number for a huge list.
pub(super) const fn certificate_request_extensions_len(
    schemes: &[SignatureScheme],
    authorities: &[&[u8]],
) -> usize {
    let mut len = (4 + 2usize).saturating_add(2usize.saturating_mul(schemes.len()));
    if authorities.is_empty() {
        return len;
    }
    len = len.saturating_add(4 + 2);
    let mut i = 0;
    while i < authorities.len() {
        len = len.saturating_add(2).saturating_add(authorities[i].len());
        i += 1;
    }
    len
}

/// The length of the `CertificateRequest` [`certificate_request`]
/// writes: the header, the empty context, the extension block's length
/// and the block.
pub(super) const fn certificate_request_len(
    schemes: &[SignatureScheme],
    authorities: &[&[u8]],
) -> usize {
    4 + 1 + 2 + certificate_request_extensions_len(schemes, authorities)
}

/// Writes a `Certificate` with an empty `certificate_request_context`
/// and no extensions on any entry.
pub(crate) fn certificate(w: &mut Writer<'_>, chain: &[&[u8]]) -> Result<(), Error> {
    w.put_u8(CERTIFICATE)?;
    w.put_u24_prefixed(|w| {
        w.put_u8_prefixed(|_| Ok(()))?;
        w.put_u24_prefixed(|w| {
            chain.iter().try_for_each(|cert| {
                w.put_u24_prefixed(|w| w.put_bytes(cert))?;
                w.put_u16_prefixed(|_| Ok(()))
            })
        })
    })
}

/// The length of the `Certificate` [`certificate`] writes.
pub(crate) fn certificate_len(chain: &[&[u8]]) -> usize {
    4 + 1 + 3 + chain.iter().map(|c| 3 + c.len() + 2).sum::<usize>()
}

/// Writes a `CertificateVerify`.
pub(crate) fn certificate_verify(
    w: &mut Writer<'_>,
    scheme: SignatureScheme,
    signature: &[u8],
) -> Result<(), Error> {
    w.put_u8(CERTIFICATE_VERIFY)?;
    w.put_u24_prefixed(|w| {
        w.put_u16(scheme.code())?;
        w.put_u16_prefixed(|w| w.put_bytes(signature))
    })
}

/// Writes a `Finished`.
pub(super) fn finished(w: &mut Writer<'_>, verify_data: &[u8]) -> Result<(), Error> {
    w.put_u8(FINISHED)?;
    w.put_u24_prefixed(|w| w.put_bytes(verify_data))
}

fn extension(
    w: &mut Writer<'_>,
    extension_type: u16,
    data: impl FnOnce(&mut Writer<'_>) -> Result<(), Error>,
) -> Result<(), Error> {
    w.put_u16(extension_type)?;
    w.put_u16_prefixed(data)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCHEMES: &[SignatureScheme] = &[
        SignatureScheme::EcdsaSecp256r1Sha256,
        SignatureScheme::RsaPssRsaeSha256,
    ];

    fn assert_request(authorities: &[&[u8]], expected: &[u8]) {
        let mut buf = [0u8; 64];
        let mut w = Writer::new(&mut buf);
        certificate_request(&mut w, SCHEMES, authorities).unwrap();
        assert_eq!(w.written(), expected);
        assert_eq!(
            expected.len(),
            certificate_request_len(SCHEMES, authorities)
        );
    }

    #[test]
    fn no_authorities_writes_signature_algorithms_alone() {
        assert_request(
            &[],
            &[
                13, 0, 0, 13, 0, 0, 10, 0, 13, 0, 6, 0, 4, 0x04, 0x03, 0x08, 0x04,
            ],
        );
    }

    #[test]
    fn authorities_follow_signature_algorithms() {
        assert_request(
            &[&[0x30, 0x00], &[0x30, 0x01, 0x05]],
            &[
                13, 0, 0, 28, 0, 0, 25, 0, 13, 0, 6, 0, 4, 0x04, 0x03, 0x08, 0x04, 0, 47, 0, 11, 0,
                9, 0, 2, 0x30, 0x00, 0, 3, 0x30, 0x01, 0x05,
            ],
        );
    }
}
