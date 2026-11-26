//! The command line the BoGo runner passes to the shim.
//!
//! Every flag the shim does not act on, or acts on only in part, makes it
//! exit as unimplemented: a flag read and then ignored would let a test
//! pass without exercising what the flag names.

mod credential;
mod value;

pub use credential::X509;
use torajs_tls::{NamedGroup, SignatureScheme};
use value::{alpn_list, ca_list, int, text};

/// TLS 1.3 as the runner spells versions.
pub const TLS13: u16 = 0x0304;

/// What one shim run is asked to do.
#[derive(Debug, Default)]
pub struct Flags {
    /// `-server`: the shim plays the server of the test.
    pub server: bool,
    /// The default credential of a server, and those added after it.
    pub credential: X509,
    pub credentials: Vec<X509>,
    /// The credential the server must choose; -1 is the default one.
    pub expect_selected_credential: Option<i64>,
    /// `-select-alpn`: the one protocol a server speaks; also the
    /// protocol it must have answered.
    pub select_alpn: Option<Vec<u8>>,
    /// `-reject-alpn`: the server refuses every protocol the client
    /// lists.
    pub reject_alpn: bool,
    pub expect_server_name: Option<String>,
    pub port: u16,
    pub shim_id: u64,
    pub ipv6: bool,
    pub host_name: Option<String>,
    pub alpn: Vec<Vec<u8>>,
    pub expect_alpn: Option<Vec<u8>>,
    pub expect_version: Option<u16>,
    pub expect_cipher: Option<u16>,
    pub verify_prefs: Vec<SignatureScheme>,
    pub client_ca_list: Vec<Vec<u8>>,
    pub expect_peer_verify_prefs: Vec<u16>,
    /// `-curves`, in order: the groups offered, the first with the key
    /// share.
    pub groups: Vec<NamedGroup>,
    pub shim_writes_first: bool,
    pub shim_shuts_down: bool,
    pub check_close_notify: bool,
    pub async_io: bool,
    pub key_update: bool,
    pub key_update_before_read: bool,
    pub read_size: usize,
    /// `-max-send-fragment`: the cap on the content of the records sent.
    pub max_send_fragment: Option<usize>,
    /// `-verify-peer`: ask the peer for a certificate; a server lets a
    /// client send none.
    pub verify_peer: bool,
    /// `-require-any-client-certificate`: a server refuses a client that
    /// sends no certificate.
    pub require_client_cert: bool,
    pub verify_fail: bool,
    /// `-use-custom-verify-callback`: BoringSSL's callback that replaces
    /// the chain check, which refuses with another alert.
    pub custom_verify: bool,
    /// `-expect-peer-cert-file`: the PEM chain a server must have
    /// received, end entity first.
    pub expect_peer_cert_file: Option<String>,
    pub expect_curve_id: Option<u16>,
    pub expect_peer_signature: Option<u16>,
    pub expect_cipher_aes: Option<u16>,
    pub expect_cipher_no_aes: Option<u16>,
    /// `Some(true)` for `-expect-hrr`, `Some(false)` for `-expect-no-hrr`.
    pub expect_hrr: Option<bool>,
    /// `-expect-extended-master-secret`: the connection must report the
    /// extended master secret, which BoringSSL also reports for TLS 1.3.
    pub expect_ems: bool,
    /// The length of keying material to export and send after the
    /// handshake, with its label and context.
    pub export_len: usize,
    pub export_label: Vec<u8>,
    pub export_context: Vec<u8>,
    /// A client offers TLS 1.2 beside TLS 1.3: in a build with the
    /// `tls12` feature unless `-no-tls12` or `-min-version` says
    /// otherwise.
    pub offer_tls12: bool,
}

impl Flags {
    /// Whether a server asks the client for a certificate.
    pub fn client_auth(&self) -> bool {
        self.verify_peer || self.require_client_cert
    }
}

/// How the command line reads.
#[derive(Debug)]
pub enum Parsed {
    Run(Box<Flags>),
    /// `-is-handshaker-supported`: the runner asks whether split
    /// handshakes can be tested.
    HandshakerQuery,
    /// A flag, or a value of one, the shim does not implement.
    Unimplemented(String),
    /// A command line the runner never passes.
    Malformed(String),
}

pub fn parse(args: &[Vec<u8>]) -> Parsed {
    match parse_inner(args) {
        Ok(Some(flags)) => Parsed::Run(Box::new(flags)),
        Ok(None) => Parsed::HandshakerQuery,
        Err(e) => e,
    }
}

fn parse_inner(args: &[Vec<u8>]) -> Result<Option<Flags>, Parsed> {
    let mut f = Flags {
        read_size: 512,
        offer_tls12: cfg!(feature = "tls12"),
        ..Flags::default()
    };
    let mut trust_cert = false;
    // the first flag seen that means something on one side only
    let mut client_only: Option<String> = None;
    let mut server_only: Option<String> = None;
    let mut args = args.iter();
    while let Some(flag) = args.next() {
        let flag = String::from_utf8_lossy(flag).into_owned();
        let mut value = || {
            args.next()
                .map(Vec::as_slice)
                .ok_or_else(|| Parsed::Malformed(format!("{flag} needs a value")))
        };
        match flag.as_str() {
            "-host-name" | "-advertise-alpn" => {
                client_only.get_or_insert_with(|| flag.clone());
            }
            "-cert-file"
            | "-key-file"
            | "-select-alpn"
            | "-reject-alpn"
            | "-decline-alpn"
            | "-expect-server-name"
            | "-require-any-client-certificate"
            | "-use-client-ca-list"
            | "-expect-peer-verify-pref"
            | "-expect-peer-cert-file"
            | "-server-preference"
            | "-signing-prefs"
            | "-new-x509-credential"
            | "-expect-selected-credential" => {
                server_only.get_or_insert_with(|| flag.clone());
            }
            _ => {}
        }
        match flag.as_str() {
            "-is-handshaker-supported" => return Ok(None),
            "-server" => f.server = true,
            "-cert-file" | "-key-file" | "-signing-prefs" => {
                credential::set(&mut f, &flag, value()?)?;
            }
            "-new-x509-credential" => f.credentials.push(X509::default()),
            "-expect-selected-credential" => {
                f.expect_selected_credential = Some(int(&flag, value()?)?);
            }
            "-select-alpn" => f.select_alpn = Some(value()?.to_vec()),
            "-reject-alpn" => f.reject_alpn = true,
            // declining is what a server without ALPN protocols does: it
            // answers none (RFC 7301 section 3.2)
            "-decline-alpn" => {}
            "-expect-server-name" => {
                f.expect_server_name = Some(text(&flag, value()?)?.to_owned());
            }
            "-port" => f.port = int(&flag, value()?)?,
            "-shim-id" => f.shim_id = int(&flag, value()?)?,
            "-ipv6" => f.ipv6 = true,
            "-host-name" => f.host_name = Some(text(&flag, value()?)?.to_owned()),
            "-advertise-alpn" => f.alpn = alpn_list(value()?)?,
            "-expect-alpn" => f.expect_alpn = Some(value()?.to_vec()),
            "-expect-version" => f.expect_version = Some(int(&flag, value()?)?),
            "-expect-cipher" => f.expect_cipher = Some(int(&flag, value()?)?),
            "-expect-cipher-aes" => f.expect_cipher_aes = Some(int(&flag, value()?)?),
            "-expect-cipher-no-aes" => f.expect_cipher_no_aes = Some(int(&flag, value()?)?),
            "-expect-curve-id" => f.expect_curve_id = Some(int(&flag, value()?)?),
            "-expect-peer-signature-algorithm" => {
                f.expect_peer_signature = Some(int(&flag, value()?)?);
            }
            "-expect-hrr" => f.expect_hrr = Some(true),
            "-expect-no-hrr" => f.expect_hrr = Some(false),
            "-expect-extended-master-secret" => f.expect_ems = true,
            // the client never renegotiates: a HelloRequest gets a warning
            // no_renegotiation, which the runner drops, and the connection
            // goes on as if it were ignored
            "-renegotiate-ignore" => {}
            "-export-keying-material" => f.export_len = int(&flag, value()?)?,
            "-export-label" => f.export_label = value()?.to_vec(),
            "-export-context" => f.export_context = value()?.to_vec(),
            // in TLS 1.3 an empty context and no context export the same
            // keying material (RFC 8446 section 7.5)
            "-use-export-context" => {}
            // the connection has no handshake call, so there is no second
            // one to make
            "-no-op-extra-handshake" => {}
            "-min-version" | "-max-version" => version(&mut f, &flag, value()?)?,
            "-verify-prefs" => {
                let code = int(&flag, value()?)?;
                let scheme =
                    SignatureScheme::from_code(code).ok_or_else(|| unimplemented(&flag))?;
                f.verify_prefs.push(scheme);
            }
            "-curves" => {
                let code = int(&flag, value()?)?;
                let group = NamedGroup::from_code(code).ok_or_else(|| unimplemented(&flag))?;
                f.groups.push(group);
            }
            // BoringSSL's cipher string configures TLS 1.2 and earlier
            // only; its TLS 1.3 suites are fixed
            "-cipher" => {
                value()?;
            }
            // the shim's verifier consults no trust store; whether ignoring
            // the anchor is sound depends on -verify-peer / -verify-fail
            "-trust-cert" => {
                value()?;
                trust_cert = true;
            }
            "-no-tls12" => f.offer_tls12 = false,
            // versions this client never offers
            "-no-tls11" | "-no-tls1" => {}
            // this client keeps no session, so it expects none
            "-expect-no-session" => {}
            // the connection has no handshake call of its own: receiving
            // and sending drive the handshake, as these flags ask
            "-implicit-handshake" => {}
            // every read of the shim looks at the data first and then
            // consumes it
            "-peek-then-read" => {}
            "-shim-writes-first" => f.shim_writes_first = true,
            "-shim-shuts-down" => f.shim_shuts_down = true,
            "-check-close-notify" => f.check_close_notify = true,
            "-async" => f.async_io = true,
            "-key-update" => f.key_update = true,
            "-key-update-before-read" => f.key_update_before_read = true,
            "-read-size" => f.read_size = int(&flag, value()?)?,
            "-max-send-fragment" => f.max_send_fragment = Some(int(&flag, value()?)?),
            "-verify-peer" => f.verify_peer = true,
            "-require-any-client-certificate" => f.require_client_cert = true,
            "-verify-fail" => f.verify_fail = true,
            // BoringSSL's custom verify callback replaces the chain check,
            // as the shim's verifier always does; it refuses with another
            // alert
            "-use-custom-verify-callback" => f.custom_verify = true,
            "-use-client-ca-list" => f.client_ca_list = ca_list(value()?)?,
            "-expect-peer-verify-pref" => f.expect_peer_verify_prefs.push(int(&flag, value()?)?),
            "-expect-peer-cert-file" => {
                f.expect_peer_cert_file = Some(text(&flag, value()?)?.to_owned());
            }
            // the server already picks its cipher suite and ALPN protocol
            // in its own order, and its group in its own order among those
            // the client sent a key share for
            "-server-preference" => {}
            // the client never renegotiates, so it can only count none
            "-expect-total-renegotiations" => {
                if int::<u32>(&flag, value()?)? != 0 {
                    return Err(unimplemented(&flag));
                }
            }
            "-resume-count" => {
                if int::<u32>(&flag, value()?)? != 0 {
                    return Err(unimplemented(&flag));
                }
            }
            _ => return Err(unimplemented(&flag)),
        }
    }
    // a flag that acts on the other side only would be read and then
    // ignored: a client given a credential, a server given a client's
    // verification settings
    if f.server
        && let Some(flag) = client_only
    {
        return Err(unimplemented(&flag));
    }
    if !f.server
        && let Some(flag) = server_only
    {
        return Err(unimplemented(&flag));
    }
    if f.reject_alpn && f.select_alpn.is_some() {
        return Err(unimplemented("-reject-alpn"));
    }
    credential::finish(&mut f)?;
    // a peer verified against the given anchor could be refused for not
    // chaining to it, which a verifier accepting every chain never checks
    // a server reads the anchor and drops it: BoringSSL's test callbacks
    // replace the chain check there and never consult it
    if !f.server && trust_cert && f.verify_peer && !f.verify_fail {
        return Err(unimplemented("-trust-cert"));
    }
    // a server that asks for no certificate has no CertificateRequest to
    // list the schemes or the names in
    if f.server && !f.client_auth() && !f.verify_prefs.is_empty() {
        return Err(unimplemented("-verify-prefs"));
    }
    if f.server && !f.client_auth() && !f.client_ca_list.is_empty() {
        return Err(unimplemented("-use-client-ca-list"));
    }
    if f.read_size == 0 {
        return Err(Parsed::Malformed("-read-size 0".into()));
    }
    Ok(Some(f))
}

/// `-min-version` and `-max-version`: a client offers TLS 1.2 at most
/// down to, and TLS 1.3 always, so a ceiling below TLS 1.3 cannot be
/// honored, since a ClientHello that offers TLS 1.2 also offers TLS 1.3.
fn version(f: &mut Flags, flag: &str, value: &[u8]) -> Result<(), Parsed> {
    let version = int::<u16>(flag, value)?;
    match flag {
        "-min-version" if version > TLS13 => Err(unimplemented(flag)),
        "-min-version" => {
            if version == TLS13 {
                f.offer_tls12 = false;
            }
            Ok(())
        }
        _ if version < TLS13 => Err(unimplemented(flag)),
        _ => Ok(()),
    }
}

fn unimplemented(flag: &str) -> Parsed {
    Parsed::Unimplemented(flag.to_owned())
}

#[cfg(test)]
#[path = "flags_tests.rs"]
mod tests;
