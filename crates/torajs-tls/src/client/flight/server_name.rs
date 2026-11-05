//! The name a server's certificate chain is verified for.

use torajs_x509::ServerName;

use crate::client::ClientConfig;
use crate::error::Error;

/// The name the server's chain is checked for: the one sent in
/// `server_name`, if any, which `given` must then match; else `given`.
pub(in crate::client) fn name_to_verify<'c>(
    config: &ClientConfig<'c>,
    given: Option<ServerName<'c>>,
) -> Result<ServerName<'c>, Error> {
    let Some(sent) = config.server_name() else {
        return given.ok_or(Error::InvalidServerName);
    };
    let sent = ServerName::try_from(sent.as_str()).map_err(|_| Error::InvalidServerName)?;
    match given {
        Some(name) if name != sent => Err(Error::InvalidServerName),
        _ => Ok(sent),
    }
}
