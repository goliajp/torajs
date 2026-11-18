//! The credentials of a server. As in BoringSSL's shim, the credential
//! flags are stateful: `-cert-file`, `-key-file` and `-signing-prefs` set
//! the default credential until `-new-x509-credential` adds one, and set
//! the credential added last from then on. Every other credential flag,
//! and every other kind of credential, is unimplemented.

use torajs_tls::SignatureScheme;

use super::value::{int, signing_prefs, text};
use super::{Flags, Parsed};

/// A certificate chain and key a server may authenticate with: the PEM
/// chain, end-entity certificate first, the PKCS #8 PEM key, and the
/// schemes it signs with, in order.
#[derive(Debug, Default)]
pub struct X509 {
    pub cert_file: Option<String>,
    pub key_file: Option<String>,
    pub signing_prefs: Vec<SignatureScheme>,
    signing_codes: Vec<u16>,
}

impl X509 {
    /// Whether any of the credential's flags was given.
    fn is_set(&self) -> bool {
        self.cert_file.is_some() || self.key_file.is_some() || !self.signing_codes.is_empty()
    }

    fn is_complete(&self) -> bool {
        self.cert_file.is_some() && self.key_file.is_some()
    }
}

/// Reads `-cert-file`, `-key-file` or `-signing-prefs` into the
/// credential it acts on.
pub fn set(f: &mut Flags, flag: &str, value: &[u8]) -> Result<(), Parsed> {
    let c = f.credentials.last_mut().unwrap_or(&mut f.credential);
    match flag {
        "-cert-file" => c.cert_file = Some(text(flag, value)?.to_owned()),
        "-key-file" => c.key_file = Some(text(flag, value)?.to_owned()),
        _ => c.signing_codes.push(int(flag, value)?),
    }
    Ok(())
}

/// Checks the credentials of a server once the command line is read.
pub fn finish(f: &mut Flags) -> Result<(), Parsed> {
    for c in std::iter::once(&mut f.credential).chain(&mut f.credentials) {
        c.signing_prefs = signing_prefs(&c.signing_codes)?;
    }
    if !f.server {
        return Ok(());
    }
    if f.credentials.iter().any(|c| !c.is_complete()) {
        return Err(Parsed::Malformed(
            "-new-x509-credential without -cert-file and -key-file".into(),
        ));
    }
    // a default credential that is only in part given would be read and
    // then dropped
    let default = &f.credential;
    if default.is_set() && !default.is_complete() || !default.is_set() && f.credentials.is_empty() {
        return Err(Parsed::Unimplemented(
            "-server without -cert-file and -key-file".into(),
        ));
    }
    Ok(())
}

impl Flags {
    /// The credentials of a server in the order it prefers them, as
    /// BoringSSL lists them: those added, in order, then the default.
    pub fn server_credentials(&self) -> impl Iterator<Item = &X509> {
        let default = Some(&self.credential).filter(|c| c.is_complete());
        self.credentials.iter().chain(default)
    }

    /// The number the runner gives the credential at `index` of
    /// [`server_credentials`](Self::server_credentials): its position
    /// among those added, and -1 for the default.
    pub fn credential_number(&self, index: usize) -> i64 {
        if index < self.credentials.len() {
            index as i64
        } else {
            -1
        }
    }
}
