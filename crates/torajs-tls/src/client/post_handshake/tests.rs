extern crate std;

use std::vec::Vec;

use super::{PostHandshake, read};
use crate::alert::AlertDescription;
use crate::error::Error;

fn message(msg_type: u8, body: &[u8]) -> Vec<u8> {
    let mut m = std::vec![msg_type];
    m.extend_from_slice(&(body.len() as u32).to_be_bytes()[1..]);
    m.extend_from_slice(body);
    m
}

/// A ticket body with a two-byte nonce, `ticket` and the extension
/// block `exts` (already length-prefixed).
fn ticket(ticket: &[u8], exts: &[u8]) -> Vec<u8> {
    let mut body = std::vec![0, 0, 0, 0x1e, 1, 2, 3, 4, 2, 0, 0];
    body.extend_from_slice(&(ticket.len() as u16).to_be_bytes());
    body.extend_from_slice(ticket);
    body.extend_from_slice(exts);
    message(4, &body)
}

#[test]
fn a_ticket_is_checked_for_form_and_dropped() {
    let early_data: &[u8] = &[0, 8, 0, 0x2a, 0, 4, 0, 0, 4, 0];
    assert_eq!(read(&ticket(b"t", &[0, 0])), Ok(PostHandshake::Ticket));
    assert_eq!(read(&ticket(b"t", early_data)), Ok(PostHandshake::Ticket));
    // an unknown extension is ignored, even above 63
    let unknown: &[u8] = &[0, 9, 0xfe, 0xfe, 0, 1, 7, 0, 0x30, 0, 0];
    assert_eq!(read(&ticket(b"t", unknown)), Ok(PostHandshake::Ticket));

    let cases: [(Vec<u8>, Error); 8] = [
        // an empty ticket
        (ticket(b"", &[0, 0]), Error::DecodeError),
        // early_data of three bytes
        (
            ticket(b"t", &[0, 7, 0, 0x2a, 0, 3, 0, 4, 0]),
            Error::DecodeError,
        ),
        // early_data twice
        (
            ticket(
                b"t",
                &[0, 16, 0, 0x2a, 0, 4, 0, 0, 4, 0, 0, 0x2a, 0, 4, 0, 0, 4, 0],
            ),
            Error::IllegalParameter,
        ),
        // an extension of other messages: key_share, server_name
        (
            ticket(b"t", &[0, 4, 0, 0x33, 0, 0]),
            Error::IllegalParameter,
        ),
        (ticket(b"t", &[0, 4, 0, 0, 0, 0]), Error::IllegalParameter),
        // bytes after the extensions, a short body
        (ticket(b"t", &[0, 0, 9]), Error::DecodeError),
        (message(4, &[0, 0, 0, 1]), Error::DecodeError),
        // the extension block runs past the end
        (ticket(b"t", &[0, 5, 0]), Error::DecodeError),
    ];
    for (m, error) in cases {
        assert_eq!(read(&m), Err(error), "{m:02x?}");
    }
}

#[test]
fn a_key_update_holds_one_byte_zero_or_one() {
    assert_eq!(
        read(&message(24, &[0])),
        Ok(PostHandshake::KeyUpdate(false))
    );
    assert_eq!(read(&message(24, &[1])), Ok(PostHandshake::KeyUpdate(true)));
    assert_eq!(read(&message(24, &[2])), Err(Error::IllegalParameter));
    assert_eq!(read(&message(24, &[])), Err(Error::DecodeError));
    assert_eq!(read(&message(24, &[0, 0])), Err(Error::DecodeError));
    assert_eq!(
        Error::IllegalParameter.alert(),
        Some(AlertDescription::IllegalParameter)
    );
}

#[test]
fn other_messages_are_unexpected_after_the_handshake() {
    // CertificateRequest without post_handshake_auth (§4.6.2), Finished,
    // ServerHello, an unknown type
    for msg_type in [13, 20, 2, 200] {
        assert_eq!(
            read(&message(msg_type, &[0, 0])),
            Err(Error::UnexpectedMessage)
        );
    }
    assert_eq!(
        Error::UnexpectedMessage.alert(),
        Some(AlertDescription::UnexpectedMessage)
    );
    // a header whose length runs past the message
    assert_eq!(read(&[24, 0, 0, 2, 0]), Err(Error::DecodeError));
}
