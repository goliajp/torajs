//! TLS 1.2 (RFC 5246) for the client: the pieces the 1.2 handshake and
//! record layer are built from.

pub(crate) mod certificate;
pub(crate) mod flight;
pub(crate) mod key_exchange;
pub(crate) mod prf;
pub(crate) mod secrets;
pub(crate) mod server_hello;

use crate::cipher_suite::CipherSuite;

/// The longest body RFC 5246 lets a message of `msg_type` the server
/// sends a TLS 1.2 client have, every vector at its ceiling; `None` for
/// `certificate`, bounded by the receive buffer, and for types the
/// handshake refuses by then.
pub(crate) const fn max_body_len(msg_type: u8) -> Option<usize> {
    Some(match msg_type {
        // hello_request, server_hello_done: empty
        0 | 14 => 0,
        // server_hello: version, random, session_id<0..32>, suite,
        // compression, extensions<0..2^16-1>
        2 => 2 + 32 + (1 + 32) + 2 + 1 + (2 + 0xffff),
        // server_key_exchange: curve type, curve, public<1..2^8-1>,
        // scheme, signature<0..2^16-1> (RFC 8422 §5.4)
        12 => 1 + 2 + (1 + 0xff) + 2 + (2 + 0xffff),
        // certificate_request: certificate_types<1..2^8-1>,
        // supported_signature_algorithms<2..2^16-2>,
        // certificate_authorities<0..2^16-1> (§7.4.4)
        13 => (1 + 0xff) + (2 + 0xfffe) + (2 + 0xffff),
        // finished: verify_data[12] (§7.4.9)
        20 => 12,
        _ => return None,
    })
}

/// Whether `suite` is one of the ECDHE_RSA suites, whose server signs
/// with an RSA key; the others are ECDHE_ECDSA.
pub(crate) const fn rsa_suite(suite: CipherSuite) -> bool {
    matches!(
        suite,
        CipherSuite::EcdheRsaAes128GcmSha256
            | CipherSuite::EcdheRsaChaCha20Poly1305Sha256
            | CipherSuite::EcdheRsaAes256GcmSha384
    )
}
