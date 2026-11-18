//! The code points of the client's `signature_algorithms` a server keeps
//! for `peer_signature_algorithms`, in the store its caller gives it: all
//! of them in the client's order, including ones this crate has no scheme
//! for, as many as the store holds of a longer list, none without a store,
//! and none when the handshake fails before the server answers.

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
use torajs_tls::server::RECOMMENDED_BUFFER_LEN;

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

/// Feeds `codes` to a fresh P-256 server, given a store of `room` code
/// points when `Some`, and returns the result and what the server kept.
fn kept(codes: &[u16], room: Option<usize>) -> (Result<(), Error>, Vec<u16>) {
    let (mut r, mut s) = (
        vec![0; RECOMMENDED_BUFFER_LEN],
        vec![0; RECOMMENDED_BUFFER_LEN],
    );
    let mut store = vec![0u16; room.unwrap_or(0)];
    let mut srv = new_server(server_config(Kind::P256), &mut r, &mut s);
    if room.is_some() {
        srv.keep_peer_signature_algorithms(&mut store).unwrap();
    }
    assert!(srv.peer_signature_algorithms().is_empty());
    let result = feed_server(&mut srv, &offering(codes));
    (result, srv.peer_signature_algorithms().to_vec())
}

#[test]
fn all_code_points_in_the_clients_order() {
    // ed25519 and a reserved value have no SignatureScheme
    let codes = [0x0807, 0x0804, 0xfafa, 0x0403];
    assert_eq!(kept(&codes, Some(64)), (Ok(()), codes.to_vec()));
}

#[test]
fn a_longer_list_is_cut_short_and_still_chosen_from() {
    // the one scheme the P-256 key signs with comes after the cut
    let mut codes: Vec<u16> = (0..100).map(|i| 0x0e00 + i).collect();
    codes[79] = 0x0403;
    let (result, first) = kept(&codes, Some(64));
    assert_eq!(result, Ok(()));
    assert_eq!(first, codes[..64]);
    let (result, first) = kept(&codes, Some(2));
    assert_eq!(result, Ok(()));
    assert_eq!(first, codes[..2]);
}

#[test]
fn none_kept_without_a_store() {
    assert_eq!(kept(&[0x0804, 0x0403], None), (Ok(()), vec![]));
}

#[test]
fn none_kept_when_the_handshake_fails() {
    let (result, first) = kept(&[0x0807], Some(64));
    assert!(result.is_err());
    assert!(first.is_empty());
}

#[test]
fn a_store_given_after_the_client_hello_is_refused() {
    let (mut r, mut s) = (
        vec![0; RECOMMENDED_BUFFER_LEN],
        vec![0; RECOMMENDED_BUFFER_LEN],
    );
    let (mut first, mut late) = ([0u16; 8], [0u16; 8]);
    let mut srv = new_server(server_config(Kind::P256), &mut r, &mut s);
    srv.keep_peer_signature_algorithms(&mut first).unwrap();
    feed_server(&mut srv, &offering(&[0x0804, 0x0403])).unwrap();
    assert_eq!(
        srv.keep_peer_signature_algorithms(&mut late),
        Err(Error::InvalidConfig)
    );
    assert_eq!(srv.peer_signature_algorithms(), [0x0804, 0x0403]);
}
