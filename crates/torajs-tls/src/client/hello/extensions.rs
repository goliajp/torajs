//! The extensions of a [`ClientHello`] (§4.2), in the order they are
//! written.

use super::super::{MAX_RECORD_SIZE_LIMIT, TLS12, TLS13, ext};
use super::{Changes, ClientHello};
use crate::codec::Writer;
use crate::error::Error;

impl ClientHello<'_> {
    pub(super) fn extensions(
        &self,
        w: &mut Writer<'_>,
        changes: Option<&Changes<'_, '_>>,
    ) -> Result<(), Error> {
        self.server_name(w)?;
        self.key_exchange(w, changes)?;
        self.trailing(w, changes)?;
        self.tls12(w)
    }

    /// `server_name`, when the configuration has a name.
    fn server_name(&self, w: &mut Writer<'_>) -> Result<(), Error> {
        if let Some(name) = self.config.server_name() {
            extension(w, ext::SERVER_NAME, |w| {
                // ServerNameList with one HostName (RFC 6066 §3)
                w.put_u16_prefixed(|w| {
                    w.put_u8(0)?;
                    w.put_u16_prefixed(|w| w.put_bytes(name.as_str().as_bytes()))
                })
            })?;
        }
        Ok(())
    }

    /// `supported_groups`, `key_share`, `supported_versions` and
    /// `signature_algorithms`.
    fn key_exchange(
        &self,
        w: &mut Writer<'_>,
        changes: Option<&Changes<'_, '_>>,
    ) -> Result<(), Error> {
        extension(w, ext::SUPPORTED_GROUPS, |w| {
            w.put_u16_prefixed(|w| {
                self.config
                    .groups()
                    .iter()
                    .try_for_each(|g| w.put_u16(g.code()))
            })
        })?;
        let share = changes.and_then(|c| c.share).unwrap_or(&self.first);
        extension(w, ext::KEY_SHARE, |w| {
            w.put_u16_prefixed(|w| {
                w.put_u16(share.group().code())?;
                w.put_u16_prefixed(|w| w.put_bytes(share.public()))
            })
        })?;
        extension(w, ext::SUPPORTED_VERSIONS, |w| {
            w.put_u8_prefixed(|w| {
                w.put_u16(TLS13)?;
                if self.config.tls12_offer().is_some() {
                    w.put_u16(TLS12)?;
                }
                Ok(())
            })
        })?;
        extension(w, ext::SIGNATURE_ALGORITHMS, |w| {
            w.put_u16_prefixed(|w| {
                self.config
                    .signature_schemes()
                    .iter()
                    .try_for_each(|s| w.put_u16(s.code()))
            })
        })
    }

    /// `cookie` in a second `ClientHello` that echoes one,
    /// `record_size_limit`, and ALPN when there are protocols.
    fn trailing(&self, w: &mut Writer<'_>, changes: Option<&Changes<'_, '_>>) -> Result<(), Error> {
        if let Some(cookie) = changes.and_then(|c| c.cookie) {
            extension(w, ext::COOKIE, |w| {
                w.put_u16_prefixed(|w| w.put_bytes(cookie))
            })?;
        }
        extension(w, ext::RECORD_SIZE_LIMIT, |w| {
            w.put_u16(MAX_RECORD_SIZE_LIMIT)
        })?;
        if !self.config.alpn().is_empty() {
            extension(w, ext::ALPN, |w| {
                w.put_u16_prefixed(|w| {
                    self.config
                        .alpn()
                        .iter()
                        .try_for_each(|p| w.put_u8_prefixed(|w| w.put_bytes(p)))
                })
            })?;
        }
        Ok(())
    }

    /// When TLS 1.2 is offered: `renegotiation_info`, empty (RFC 5746
    /// §3.4), `extended_master_secret` and `ec_point_formats` with
    /// uncompressed alone (RFC 8422 §5.1.2).
    fn tls12(&self, w: &mut Writer<'_>) -> Result<(), Error> {
        if self.config.tls12_offer().is_none() {
            return Ok(());
        }
        extension(w, ext::RENEGOTIATION_INFO, |w| w.put_u8(0))?;
        extension(w, ext::EXTENDED_MASTER_SECRET, |_| Ok(()))?;
        extension(w, ext::EC_POINT_FORMATS, |w| {
            w.put_u8_prefixed(|w| w.put_u8(0))
        })
    }
}

/// One `Extension`: its type and its data behind a two-byte length.
fn extension(
    w: &mut Writer<'_>,
    extension_type: u16,
    data: impl FnOnce(&mut Writer<'_>) -> Result<(), Error>,
) -> Result<(), Error> {
    w.put_u16(extension_type)?;
    w.put_u16_prefixed(data)
}
