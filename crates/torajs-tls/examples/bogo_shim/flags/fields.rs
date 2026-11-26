//! What one shim run is asked to do, as the command line sets it.

use super::X509;
use torajs_tls::{NamedGroup, SignatureScheme};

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
