//! The code points of the client's `signature_algorithms` a server keeps
//! for `peer_signature_algorithms`: all of them in the client's order,
//! including ones this crate has no scheme for, the first
//! `MAX_PEER_SIGNATURE_ALGORITHMS` of a longer list, and none when the
//! handshake fails before the server answers.

mod common;
#[path = "common/conn.rs"]
mod conn;
#[path = "common/server.rs"]
mod server;
#[path = "common/stepped.rs"]
mod stepped;

use common::{join, split};
use conn::plain_record;
use server::{Kind, client_config, feed_server, server_config};
use stepped::{HS, hello, new_server};
use torajs_tls::Error;
use torajs_tls::server::{MAX_PEER_SIGNATURE_ALGORITHMS, RECOMMENDED_BUFFER_LEN};

/// A `ClientHello` record whose `signature_algorithms` lists `codes`.
fn offering(codes: &[u16]) -> Vec<u8> {
    let (_, message) = hello(client_config());
    let (head, mut exts) = split(&message);
    let list: Vec<u8> = codes.iter().flat_map(|c| c.to_be_bytes()).collect();
    let mut data = u16::try_from(list.len()).unwrap().to_be_bytes().to_vec();
    data.extend(list);
    exts.iter_mut().find(|(t, _)| *t == 13).unwrap().1 = data;
    plain_record(HS, &join(&head, &exts))
}

/// Feeds `codes` to a fresh P-256 server and returns the result and what
/// the server kept.
fn kept(codes: &[u16]) -> (Result<(), Error>, Vec<u16>) {
    let (mut r, mut s) = (
        vec![0; RECOMMENDED_BUFFER_LEN],
        vec![0; RECOMMENDED_BUFFER_LEN],
    );
    let mut srv = new_server(server_config(Kind::P256), &mut r, &mut s);
    assert!(srv.peer_signature_algorithms().is_empty());
    let result = feed_server(&mut srv, &offering(codes));
    (result, srv.peer_signature_algorithms().to_vec())
}

#[test]
fn all_code_points_in_the_clients_order() {
    // ed25519 and a reserved value have no SignatureScheme
    let codes = [0x0807, 0x0804, 0xfafa, 0x0403];
    assert_eq!(kept(&codes), (Ok(()), codes.to_vec()));
}

#[test]
fn a_longer_list_is_cut_short_and_still_chosen_from() {
    // the one scheme the P-256 key signs with comes after the cut
    let mut codes: Vec<u16> = (0..100).map(|i| 0x0e00 + i).collect();
    codes[79] = 0x0403;
    let (result, first) = kept(&codes);
    assert_eq!(result, Ok(()));
    assert_eq!(first, codes[..MAX_PEER_SIGNATURE_ALGORITHMS]);
}

#[test]
fn none_kept_when_the_handshake_fails() {
    let (result, first) = kept(&[0x0807]);
    assert!(result.is_err());
    assert!(first.is_empty());
}
