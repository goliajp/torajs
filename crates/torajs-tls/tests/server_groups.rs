//! The server's `EncryptedExtensions` lists every group it accepts in
//! `supported_groups` when it agreed on another than its most preferred
//! one (RFC 8446 §4.2.7), and leaves it out otherwise; this crate's
//! client reads the flight either way.

#[path = "common/conn.rs"]
mod conn;
#[path = "common/server.rs"]
mod server;
#[path = "common/stepped.rs"]
mod stepped;

use conn::plain_record;
use server::{Kind, client_config, drain_server, feed_server, server_config};
use stepped::{HS, hello, new_server, read_flight};
use torajs_tls::NamedGroup;
use torajs_tls::client::ClientConfig;
use torajs_tls::server::{RECOMMENDED_BUFFER_LEN, ServerConfig};

/// The body of the `supported_groups` extension in the server's
/// `EncryptedExtensions`, if it sent one, and the group agreed on.
fn sent_groups(
    client: ClientConfig<'static>,
    server: ServerConfig<'static>,
) -> (Option<NamedGroup>, Option<Vec<u8>>) {
    let (hello, sent) = hello(client);
    let (mut r, mut s) = (
        vec![0; RECOMMENDED_BUFFER_LEN],
        vec![0; RECOMMENDED_BUFFER_LEN],
    );
    let mut srv = new_server(server, &mut r, &mut s);
    feed_server(&mut srv, &plain_record(HS, &sent)).unwrap();
    let out = drain_server(&mut srv);
    let (_, records) = read_flight(&hello, &sent, &out);
    let messages: Vec<u8> = records.into_iter().flat_map(|(_, m)| m).collect();
    assert_eq!(messages[0], 8, "EncryptedExtensions first");
    let len = usize::from(u16::from_be_bytes([messages[4], messages[5]]));
    let mut exts = &messages[6..6 + len];
    let mut groups = None;
    while !exts.is_empty() {
        let ty = u16::from_be_bytes([exts[0], exts[1]]);
        let n = usize::from(u16::from_be_bytes([exts[2], exts[3]]));
        if ty == 10 {
            groups = Some(exts[4..4 + n].to_vec());
        }
        exts = &exts[4 + n..];
    }
    (srv.key_exchange_group(), groups)
}

#[test]
fn supported_groups_when_the_server_prefers_another() {
    // the client's share is in the server's first group
    let (group, groups) = sent_groups(client_config(), server_config(Kind::P256));
    assert_eq!((group, groups), (Some(NamedGroup::X25519), None));
    // a P-384 share, which the server accepts, though it prefers X25519
    let client = client_config()
        .with_groups(&[NamedGroup::Secp384r1, NamedGroup::X25519])
        .unwrap();
    let (group, groups) = sent_groups(client, server_config(Kind::P256));
    let all = [0, 6, 0, 0x1d, 0, 0x17, 0, 0x18];
    assert_eq!(group, Some(NamedGroup::Secp384r1));
    assert_eq!(groups.as_deref(), Some(&all[..]));
    // every group the server supports, the client's or not
    let client = client_config()
        .with_groups(&[NamedGroup::Secp256r1])
        .unwrap();
    let server = server_config(Kind::P256)
        .with_groups(&[NamedGroup::Secp384r1, NamedGroup::Secp256r1])
        .unwrap();
    let (group, groups) = sent_groups(client, server);
    assert_eq!(group, Some(NamedGroup::Secp256r1));
    assert_eq!(groups.as_deref(), Some(&[0, 4, 0, 0x18, 0, 0x17][..]));
}
