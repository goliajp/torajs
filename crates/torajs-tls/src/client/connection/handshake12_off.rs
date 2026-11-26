//! Without the `tls12` feature the client never offers TLS 1.2, so no
//! `ServerHello` is taken as one.

use super::state::{Link, State};
use crate::error::Error;

pub(super) fn agree<V>(_: &mut State<'_, V>, _: &mut Link<'_, '_>, _: &[u8]) -> Result<(), Error> {
    Err(Error::ProtocolVersion)
}
