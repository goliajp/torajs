//! Every byte a server with one certificate chain sends, pinned by its
//! SHA-256: with fixed entropy on both sides the client's `ClientHello`
//! and the server's answer are fixed, so a change to how the server picks
//! its chain, key or signature scheme that alters a single byte of the
//! handshake shows up here.

#[path = "common/server.rs"]
mod server;

use server::{Buffers, Client, Kind, Server, client_config, server_config};
use torajs_crypto::Digest;
use torajs_crypto::sha2::Sha256;
use torajs_tls::client::ClientConfig;
use torajs_tls::server::ServerConfig;
use torajs_tls::{NamedGroup, SignatureScheme};

/// Runs the handshake to its end and returns everything the server sent.
fn server_output(client: ClientConfig<'static>, server: ServerConfig<'static>) -> Vec<u8> {
    let mut b = Buffers::new();
    let (mut c, mut s) = b.connect(client, server);
    let out = exchange(&mut c, &mut s);
    assert!(!s.is_handshaking() && !c.is_handshaking());
    out
}

fn exchange(c: &mut Client<'_>, s: &mut Server<'_>) -> Vec<u8> {
    let mut sent = Vec::new();
    loop {
        let mut moved = false;
        while !c.send_buf().is_empty() {
            let n = c.send_buf().len().min(s.recv_buf().len());
            let bytes = c.send_buf()[..n].to_vec();
            c.send_ack(n).unwrap();
            s.recv_buf()[..n].copy_from_slice(&bytes);
            s.recv_ack(n).unwrap();
            moved = true;
        }
        while !s.send_buf().is_empty() {
            let n = s.send_buf().len().min(c.recv_buf().len());
            let bytes = s.send_buf()[..n].to_vec();
            s.send_ack(n).unwrap();
            sent.extend_from_slice(&bytes);
            c.recv_buf()[..n].copy_from_slice(&bytes);
            c.recv_ack(n).unwrap();
            moved = true;
        }
        if !moved {
            return sent;
        }
    }
}

fn digest(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

fn x25519_client() -> ClientConfig<'static> {
    client_config().with_groups(&[NamedGroup::X25519]).unwrap()
}

#[test]
fn rsa() {
    assert_eq!(
        digest(&server_output(x25519_client(), server_config(Kind::Rsa))),
        "b11f36610d908c7fdbc3dd2b19212db9e33ea45ca6f45460629ed770330add88"
    );
}

#[test]
fn p256() {
    assert_eq!(
        digest(&server_output(x25519_client(), server_config(Kind::P256))),
        "bb7636863ffe1e8dc7c321fbfdb652d46f1636d7ee49fc022572303e106cbf45"
    );
}

#[test]
fn p384() {
    assert_eq!(
        digest(&server_output(x25519_client(), server_config(Kind::P384))),
        "b6276b259e7e95c87ff5ae0280aea5481a4f71e65b4f19a890b347d02b257cc0"
    );
}

#[test]
fn rsa_when_the_client_takes_pss_sha384_only() {
    let client = x25519_client()
        .with_signature_schemes(&[SignatureScheme::RsaPssRsaeSha384])
        .unwrap();
    assert_eq!(
        digest(&server_output(client, server_config(Kind::Rsa))),
        "bfb3098a37b6317661d7ba5c12dcde9ba483e5c76e9e29697ddbfa15fd9178dc"
    );
}

#[test]
fn p256_after_a_hello_retry() {
    // the client's only share is in X25519, which the server does not take
    let client = client_config()
        .with_groups(&[NamedGroup::X25519, NamedGroup::Secp256r1])
        .unwrap();
    let server = server_config(Kind::P256)
        .with_groups(&[NamedGroup::Secp256r1])
        .unwrap();
    let mut b = Buffers::new();
    let (mut c, mut s) = b.connect(client, server);
    let out = exchange(&mut c, &mut s);
    assert!(s.hello_retried() && !s.is_handshaking());
    assert_eq!(
        digest(&out),
        "9d8072a50e05f28ddea8bcea326ab7344b77fdac5524732d9a9e3682de8e1aa0"
    );
}
