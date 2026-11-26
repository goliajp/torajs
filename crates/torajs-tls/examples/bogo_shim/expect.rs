//! What a test expects of the connection once its handshake is done.

use torajs_tls::client::{self, ServerCertVerifier};

use crate::flags::Flags;
use crate::link::{Endpoint, Failure, Link};

pub fn check_expectations<C: Endpoint>(link: &Link<C>, f: &Flags) -> Result<(), Failure> {
    check_version_and_cipher(link, f)?;
    let group = link.conn.key_exchange_group().map(|g| g.code());
    if let Some(expected) = f.expect_curve_id
        && group != Some(expected)
    {
        return Err(Failure::Shim(format!(
            "group {group:?}, expected {expected:#06x}"
        )));
    }
    if let Some(expected) = f.expect_hrr
        && link.conn.hello_retried() != expected
    {
        return Err(Failure::Shim(format!(
            "HelloRetryRequest {}, expected {expected}",
            link.conn.hello_retried()
        )));
    }
    if let Some(expected) = &f.expect_alpn
        && link.conn.alpn() != Some(expected.as_slice())
    {
        return Err(Failure::Shim(format!(
            "ALPN {:?}, expected {expected:?}",
            link.conn.alpn()
        )));
    }
    Ok(())
}

pub fn check_client<V: ServerCertVerifier>(
    conn: &client::Connection<'_, '_, V>,
    f: &Flags,
) -> Result<(), Failure> {
    let scheme = conn.peer_signature_scheme().map(|s| s.code());
    if let Some(expected) = f.expect_peer_signature
        && scheme != Some(expected)
    {
        return Err(Failure::Shim(format!(
            "peer signature scheme {scheme:?}, expected {expected:#06x}"
        )));
    }
    Ok(())
}

/// The version, the extended master secret and the cipher suite.
fn check_version_and_cipher<C: Endpoint>(link: &Link<C>, f: &Flags) -> Result<(), Failure> {
    let version = link.conn.version();
    if let Some(expected) = f.expect_version
        && version != Some(expected)
    {
        return Err(Failure::Shim(format!(
            "version {version:?}, expected {expected:#06x}"
        )));
    }
    // a TLS 1.2 handshake completes only with the extended master secret,
    // and BoringSSL reports it for every TLS 1.3 connection
    if f.expect_ems && !matches!(version, Some(0x0303 | 0x0304)) {
        return Err(Failure::Shim(format!(
            "version {version:?} has no extended master secret"
        )));
    }
    let suite = link.conn.cipher_suite().map(|s| s.code());
    if let Some(expected) = f.expect_cipher
        && suite != Some(expected)
    {
        return Err(Failure::Shim(format!(
            "cipher {suite:?}, expected {expected:#06x}"
        )));
    }
    let has_aes = link.cpu_has_aes();
    let expected_cipher = if has_aes {
        f.expect_cipher_aes
    } else {
        f.expect_cipher_no_aes
    };
    if let Some(expected) = expected_cipher
        && suite != Some(expected)
    {
        return Err(Failure::Shim(format!(
            "cipher {suite:?}, expected {expected:#06x} (AES hardware: {has_aes})"
        )));
    }
    Ok(())
}
