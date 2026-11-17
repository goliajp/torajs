//! The extensions of a `ClientHello` that a server acts on (§4.2).

use super::codes::{self, Window};
use crate::client::DnsName;
use crate::client::ext;
use crate::codec::Reader;
use crate::error::Error;

/// `host_name`, the one `NameType` of `server_name` (RFC 6066 §3).
const HOST_NAME: u8 = 0;
/// The least `record_size_limit` a peer may send (RFC 8449 §4).
const MIN_RECORD_SIZE_LIMIT: u16 = 64;

/// The extensions a server reads, each checked for form; the content of
/// a list is kept without its length prefix.
#[derive(Default)]
pub(super) struct Extensions<'m> {
    pub(super) versions: Option<&'m [u8]>,
    pub(super) groups: Option<&'m [u8]>,
    pub(super) key_shares: Option<&'m [u8]>,
    pub(super) signature_algorithms: Option<&'m [u8]>,
    pub(super) alpn: Option<&'m [u8]>,
    pub(super) server_name: Option<&'m str>,
    pub(super) record_size_limit: Option<u16>,
    pub(super) early_data: bool,
    pub(super) pre_shared_key: bool,
    pub(super) psk_key_exchange_modes: bool,
}

impl<'m> Extensions<'m> {
    /// Reads an extension block.
    ///
    /// An extension listed twice is a `decode_error`: §4.2 forbids it
    /// without naming an alert, and of the two §6.2 allows for it,
    /// `decode_error` is the one other implementations send.
    /// `pre_shared_key` anywhere but
    /// last is an `illegal_parameter` (§4.2.11); malformed data in an
    /// extension the server reads is a `decode_error`. Extensions this
    /// server does not act on are skipped, as §4.2 asks; of
    /// `pre_shared_key` and `psk_key_exchange_modes` only their presence
    /// is kept: the server accepts no pre-shared key and goes on with a
    /// full handshake (§4.2.11). A `server_name` whose host name is not a
    /// DNS name is ignored.
    pub(super) fn read(block: &'m [u8]) -> Result<Self, Error> {
        let mut exts = Extensions::default();
        let repeat = codes::first_repeat(|| extension_types(block));
        let mut r = Reader::new(block);
        while !r.is_empty() {
            if repeat == Some(block.len() - r.remaining()) {
                return Err(Error::DecodeError);
            }
            let extension_type = r.read_u16()?;
            let data = r.read_u16_prefixed()?;
            match extension_type {
                ext::SUPPORTED_VERSIONS => exts.versions = Some(u16_list(data, read_u8_list)?),
                ext::SUPPORTED_GROUPS => exts.groups = Some(u16_list(data, read_u16_list)?),
                ext::KEY_SHARE => exts.key_shares = Some(read_key_shares(data)?),
                ext::SIGNATURE_ALGORITHMS => {
                    exts.signature_algorithms = Some(u16_list(data, read_u16_list)?);
                }
                ext::ALPN => exts.alpn = Some(read_alpn(data)?),
                ext::SERVER_NAME => exts.server_name = read_server_name(data)?,
                ext::RECORD_SIZE_LIMIT => {
                    let mut d = Reader::new(data);
                    let limit = d.read_u16()?;
                    d.finish()?;
                    if limit < MIN_RECORD_SIZE_LIMIT {
                        return Err(Error::IllegalParameter);
                    }
                    exts.record_size_limit = Some(limit);
                }
                ext::EARLY_DATA => {
                    if !data.is_empty() {
                        return Err(Error::DecodeError);
                    }
                    exts.early_data = true;
                }
                ext::PRE_SHARED_KEY if !r.is_empty() => return Err(Error::IllegalParameter),
                ext::PRE_SHARED_KEY => exts.pre_shared_key = true,
                ext::PSK_KEY_EXCHANGE_MODES => exts.psk_key_exchange_modes = true,
                // cookie (never asked for) and the rest
                _ => {}
            }
        }
        Ok(exts)
    }

    /// The rules between extensions: `pre_shared_key` comes with
    /// `psk_key_exchange_modes`, else a `missing_extension` (§4.2.9);
    /// every key share is for a group in `supported_groups`, and no group
    /// has two (§4.2.8), else an `illegal_parameter`.
    pub(super) fn check(&self) -> Result<(), Error> {
        if self.pre_shared_key && !self.psk_key_exchange_modes {
            return Err(Error::MissingExtension);
        }
        let (Some(shares), Some(groups)) = (self.key_shares, self.groups) else {
            return Ok(());
        };
        let listed = || {
            groups
                .as_chunks::<2>()
                .0
                .iter()
                .map(|&p| u16::from_be_bytes(p))
        };
        for w in codes::windows(share_groups(shares)) {
            let in_window = |&code: &u16| codes::window(code) == w;
            let (mut known, mut shared) = (Window::new(), Window::new());
            listed().filter(in_window).for_each(|code| {
                known.insert(code);
            });
            for group in share_groups(shares).filter(in_window) {
                if !known.contains(group) || !shared.insert(group) {
                    return Err(Error::IllegalParameter);
                }
            }
        }
        Ok(())
    }
}

/// The type of each extension of `block` with its offset, up to the
/// first one that is malformed.
fn extension_types(block: &[u8]) -> impl Iterator<Item = (usize, u16)> + '_ {
    let mut r = Reader::new(block);
    core::iter::from_fn(move || {
        let at = block.len() - r.remaining();
        let code = r.read_u16().ok()?;
        r.read_u16_prefixed().ok()?;
        Some((at, code))
    })
}

/// The group of each entry of `client_shares`, read already by
/// [`read_key_shares`].
fn share_groups(shares: &[u8]) -> impl Iterator<Item = u16> + '_ {
    let mut r = Reader::new(shares);
    core::iter::from_fn(move || {
        let group = r.read_u16().ok()?;
        r.read_u16_prefixed().ok()?;
        Some(group)
    })
}

/// The content of a list of two-byte code points with a prefix read by
/// `read`, at least one entry long.
fn u16_list<'m>(
    data: &'m [u8],
    read: fn(&mut Reader<'m>) -> Result<&'m [u8], Error>,
) -> Result<&'m [u8], Error> {
    let mut r = Reader::new(data);
    let list = read(&mut r)?;
    r.finish()?;
    if list.is_empty() || list.len() % 2 != 0 {
        return Err(Error::DecodeError);
    }
    Ok(list)
}

fn read_u8_list<'m>(r: &mut Reader<'m>) -> Result<&'m [u8], Error> {
    r.read_u8_prefixed()
}

fn read_u16_list<'m>(r: &mut Reader<'m>) -> Result<&'m [u8], Error> {
    r.read_u16_prefixed()
}

/// `client_shares`: entries of a group and a non-empty key (§4.2.8).
fn read_key_shares(data: &[u8]) -> Result<&[u8], Error> {
    let mut r = Reader::new(data);
    let shares = r.read_u16_prefixed()?;
    r.finish()?;
    let mut r = Reader::new(shares);
    while !r.is_empty() {
        r.read_u16()?;
        if r.read_u16_prefixed()?.is_empty() {
            return Err(Error::DecodeError);
        }
    }
    Ok(shares)
}

/// `ProtocolNameList`: at least one non-empty name (RFC 7301 §3.1).
fn read_alpn(data: &[u8]) -> Result<&[u8], Error> {
    let mut r = Reader::new(data);
    let list = r.read_u16_prefixed()?;
    r.finish()?;
    let mut r = Reader::new(list);
    if r.is_empty() {
        return Err(Error::DecodeError);
    }
    while !r.is_empty() {
        if r.read_u8_prefixed()?.is_empty() {
            return Err(Error::DecodeError);
        }
    }
    Ok(list)
}

/// The host name of a `ServerNameList` (RFC 6066 §3): a non-empty list
/// with at most one `host_name`, itself not empty. A name of another
/// type is skipped; a host name that is not a DNS name gives `None`.
fn read_server_name(data: &[u8]) -> Result<Option<&str>, Error> {
    let mut r = Reader::new(data);
    let list = r.read_u16_prefixed()?;
    r.finish()?;
    let mut r = Reader::new(list);
    if r.is_empty() {
        return Err(Error::DecodeError);
    }
    let mut host = None;
    while !r.is_empty() {
        let name_type = r.read_u8()?;
        let name = r.read_u16_prefixed()?;
        if name_type == HOST_NAME {
            if name.is_empty() || host.is_some() {
                return Err(Error::DecodeError);
            }
            host = Some(name);
        }
    }
    // without a trailing dot, so at most 253 bytes
    Ok(host
        .and_then(|name| core::str::from_utf8(name).ok())
        .and_then(|name| DnsName::new(name).ok())
        .map(|name| name.as_str()))
}
