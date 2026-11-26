//! TLS 1.2 (RFC 5246) for the client: the pieces the 1.2 handshake and
//! record layer are built from.

pub(crate) mod prf;
pub(crate) mod secrets;
pub(crate) mod server_hello;

/// Extension types TLS 1.2 adds to those of TLS 1.3.
pub(crate) mod ext {
    /// `ec_point_formats` (RFC 8422 §5.1.2).
    pub(crate) const EC_POINT_FORMATS: u16 = 11;
    /// `extended_master_secret` (RFC 7627 §5.1).
    pub(crate) const EXTENDED_MASTER_SECRET: u16 = 23;
    /// `renegotiation_info` (RFC 5746 §3.2).
    pub(crate) const RENEGOTIATION_INFO: u16 = 0xff01;
}
