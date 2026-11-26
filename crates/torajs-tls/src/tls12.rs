//! TLS 1.2 (RFC 5246) for the client: the pieces the 1.2 handshake and
//! record layer are built from.

pub(crate) mod prf;
pub(crate) mod secrets;
