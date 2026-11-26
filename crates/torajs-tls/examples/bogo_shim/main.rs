//! A shim for BoringSSL's TLS test runner (BoGo).
//!
//! The runner starts the shim with `-port` and `-shim-id` and the flags
//! of one test. The shim connects to the runner over loopback TCP, sends
//! its id as a 64-bit little-endian integer, and plays the client of the
//! test, or with `-server` its server: the handshake, then echoing each
//! piece of application data back with every bit flipped. It exits 0 on
//! success, 1 on failure with the reason on stderr, and 89 for a test
//! that needs something it does not implement. `config.json` beside this file is the runner's
//! `-shim-config`; a shim built with the `tls12` feature offers TLS 1.2 as
//! a client and takes `config_tls12.json` instead, which runs the TLS 1.2
//! client cases and disables the rest, each with its reason.
//!
//! ```text
//! cargo build --release -p torajs-tls --example bogo_shim
//! cd boringssl/ssl/test/runner
//! go test -shim-path <target>/release/examples/bogo_shim \
//!     -shim-config <this directory>/config.json \
//!     -allow-unimplemented -loose-errors
//! ```

mod flags;
mod link;
#[path = "../get/pem.rs"]
mod pem;
mod server;

use std::fs::File;
use std::io::{Read, Write};
use std::net::{Ipv4Addr, Ipv6Addr, TcpStream};
use std::os::unix::ffi::OsStringExt;
use std::process::ExitCode;
use std::time::{SystemTime, UNIX_EPOCH};

use flags::{Flags, Parsed};
use link::{Endpoint, Failure, Link};
use server::{Loaded, run_server};
use torajs_crypto::cpu::{CpuFeatures, Feature};
use torajs_crypto::rand::{EntropyError, EntropySource};
use torajs_tls::client::{
    self, ClientConfig, ClientHello, DnsName, KeyUpdateRequest, ServerCertVerifier, ServerCheck,
};
use torajs_tls::torajs_x509::{Cert, ServerName, UnixTime};
use torajs_tls::{AlertDescription, MIN_BUFFER_LEN, SignatureScheme};

const UNIMPLEMENTED: u8 = 89;

fn main() -> ExitCode {
    let args: Vec<Vec<u8>> = std::env::args_os().skip(1).map(|a| a.into_vec()).collect();
    match flags::parse(&args) {
        Parsed::HandshakerQuery => {
            println!("No");
            ExitCode::SUCCESS
        }
        Parsed::Unimplemented(flag) => {
            eprintln!("unimplemented: {flag}");
            ExitCode::from(UNIMPLEMENTED)
        }
        Parsed::Malformed(why) => {
            eprintln!("bad command line: {why}");
            ExitCode::FAILURE
        }
        Parsed::Run(flags) => match run(&flags) {
            Ok(()) => ExitCode::SUCCESS,
            Err(failure @ Failure::Unimplemented(_)) => {
                eprintln!("{failure}");
                ExitCode::from(UNIMPLEMENTED)
            }
            Err(failure) => {
                eprintln!("{failure}");
                ExitCode::FAILURE
            }
        },
    }
}

/// Accepts every chain, or refuses every chain with `-verify-fail` and
/// the alert of [`refusal`], as BoringSSL's test callbacks do; a refusal
/// ends the handshake only with `-verify-peer`.
struct ShimVerifier {
    refuse: bool,
    custom: bool,
}

impl ServerCertVerifier for ShimVerifier {
    fn verify_server_cert<'a>(
        &self,
        _end_entity: &Cert<'a>,
        _intermediates: &[&'a [u8]],
        _server_name: &ServerName<'_>,
        _now: UnixTime,
    ) -> Result<(), torajs_tls::Rejection> {
        if self.refuse {
            Err(refusal(self.custom))
        } else {
            Ok(())
        }
    }
}

/// The refusal of BoringSSL's test callbacks under `-verify-fail`: its
/// X.509 callback sets `X509_V_ERR_APPLICATION_VERIFICATION`, which it
/// answers with `handshake_failure`; its custom callback returns
/// `ssl_verify_invalid`, answered with `certificate_unknown`.
fn refusal(custom: bool) -> torajs_tls::Rejection {
    let alert = if custom {
        AlertDescription::CertificateUnknown
    } else {
        AlertDescription::HandshakeFailure
    };
    torajs_tls::Rejection::with_alert(alert).expect("an error alert")
}

fn now() -> Result<UnixTime, Failure> {
    let since = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|e| Failure::Shim(e.to_string()))?;
    Ok(UnixTime::from_secs(since.as_secs()))
}

struct OsEntropy(File);

impl EntropySource for OsEntropy {
    fn fill(&mut self, buf: &mut [u8]) -> Result<(), EntropyError> {
        self.0.read_exact(buf).map_err(|_| EntropyError)
    }
}

fn cpu_features() -> CpuFeatures {
    let cpu = CpuFeatures::compile_time();
    #[cfg(target_arch = "x86_64")]
    {
        let mut cpu = cpu;
        for (detected, feature) in [
            (is_x86_feature_detected!("aes"), Feature::X86Aes),
            (is_x86_feature_detected!("pclmulqdq"), Feature::X86Pclmulqdq),
            (is_x86_feature_detected!("sha"), Feature::X86Sha),
            (is_x86_feature_detected!("ssse3"), Feature::X86Ssse3),
        ] {
            if detected {
                // SAFETY: the running CPU reports the feature
                cpu = unsafe { cpu.with(feature) };
            }
        }
        cpu
    }
    #[cfg(not(target_arch = "x86_64"))]
    {
        let _ = Feature::X86Aes;
        cpu
    }
}

fn run(f: &Flags) -> Result<(), Failure> {
    // the credentials are read before connecting, so that a key the shim
    // cannot sign with ends the test as unimplemented, not as a dropped
    // connection
    let credentials = if f.server {
        Some(Loaded::load_all(f)?)
    } else {
        None
    };
    let mut sock = if f.ipv6 {
        TcpStream::connect((Ipv6Addr::LOCALHOST, f.port))?
    } else {
        TcpStream::connect((Ipv4Addr::LOCALHOST, f.port))?
    };
    sock.set_nodelay(true)?;
    sock.write_all(&f.shim_id.to_le_bytes())?;
    match &credentials {
        Some(loaded) => run_server(f, sock, loaded),
        None => run_client(f, sock),
    }
}

fn run_client(f: &Flags, sock: TcpStream) -> Result<(), Failure> {
    let alpn: Vec<&[u8]> = f.alpn.iter().map(Vec::as_slice).collect();
    let schemes: &[SignatureScheme] = &f.verify_prefs;
    let mut config = ClientConfig::new().with_alpn(&alpn)?;
    if !schemes.is_empty() {
        config = config.with_signature_schemes(schemes)?;
    }
    if !f.groups.is_empty() {
        config = config.with_groups(&f.groups)?;
    }
    if let Some(name) = &f.host_name {
        config = config.with_server_name(DnsName::new(name)?);
    }
    #[cfg(feature = "tls12")]
    if f.offer_tls12 {
        config = config.with_min_version(torajs_tls::ProtocolVersion::Tls12);
    }
    let mut entropy = OsEntropy(File::open("/dev/urandom")?);
    let hello = ClientHello::new(config, &mut entropy)?;

    let verifier = ShimVerifier {
        refuse: f.verify_fail && f.verify_peer,
        custom: f.custom_verify,
    };
    let mut check = ServerCheck::new(verifier, now()?);
    if f.host_name.is_none() {
        let loopback = ServerName::try_from("127.0.0.1").map_err(torajs_tls::Error::Certificate)?;
        check = check.with_server_name(loopback);
    }

    let (mut recv, mut send) = (
        vec![0u8; client::RECOMMENDED_BUFFER_LEN],
        vec![0u8; MIN_BUFFER_LEN],
    );
    let cpu = cpu_features();
    let mut conn = client::Connection::new(hello, check, cpu, &mut recv, &mut send)?;
    if let Some(len) = f.max_send_fragment {
        conn.set_max_send_fragment(len)?;
    }
    let mut link = Link::new(conn, sock, f.async_io, cpu);
    let result = drive(&mut link, f, check_client);
    if result.is_err() {
        link.flush_after_failure();
    }
    result
}

fn drive<C: Endpoint>(
    link: &mut Link<C>,
    f: &Flags,
    check_side: impl Fn(&C, &Flags) -> Result<(), Failure>,
) -> Result<(), Failure> {
    while link.conn.is_handshaking() {
        if !link.exchange()? {
            return Err(Failure::Shim("end of stream during the handshake".into()));
        }
    }
    link.flush()?;
    check_expectations(link, f)?;
    check_side(&link.conn, f)?;

    if f.export_len > 0 {
        let mut out = vec![0u8; f.export_len];
        link.conn
            .export_keying_material(&f.export_label, &f.export_context, &mut out)?;
        link.write_all(&out)?;
    }

    if f.shim_writes_first {
        link.write_all(b"hello")?;
    }
    if !f.shim_shuts_down {
        echo(link, f)?;
    }
    // without -check-close-notify, BoringSSL's shim shuts down quietly:
    // no close_notify sent, none awaited
    if f.check_close_notify {
        link.conn.close()?;
        link.flush()?;
        if f.shim_shuts_down {
            while !link.conn.peer_closed() {
                if !link.conn.read_plain().is_empty() {
                    return Err(Failure::Shim("application data after close_notify".into()));
                }
                if !link.exchange()? {
                    return Err(Failure::Shim("end of stream before close_notify".into()));
                }
            }
        } else if !link.conn.peer_closed() {
            return Err(Failure::Shim("end of stream without close_notify".into()));
        }
    }
    Ok(())
}

/// Reads application data, at most `-read-size` bytes at a time, and
/// writes each piece back with its bits flipped, until the peer closes.
fn echo<C: Endpoint>(link: &mut Link<C>, f: &Flags) -> Result<(), Failure> {
    loop {
        if f.key_update_before_read {
            link.conn.key_update(KeyUpdateRequest::NotRequested)?;
        }
        while link.conn.read_plain().is_empty() {
            if link.conn.peer_closed() || !link.exchange()? {
                return Ok(());
            }
        }
        let plain = link.conn.read_plain();
        let n = plain.len().min(f.read_size);
        let data: Vec<u8> = plain[..n].iter().map(|b| b ^ 0xff).collect();
        link.conn.read_ack(n)?;
        if f.key_update {
            link.conn.key_update(KeyUpdateRequest::NotRequested)?;
        }
        link.write_all(&data)?;
    }
}

fn check_expectations<C: Endpoint>(link: &Link<C>, f: &Flags) -> Result<(), Failure> {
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

fn check_client<V: ServerCertVerifier>(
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
