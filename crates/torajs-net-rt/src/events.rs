//! An event as the module reads it: its fields as Latin-1 strings, a
//! message's body apart, and the names Node gives socket errnos.

use crate::inbound::Message;
use crate::registry::Event;

/// The fields of `event`, and the body of a message (empty otherwise).
pub fn fields(event: Event) -> (Vec<Vec<u8>>, Vec<u8>) {
    let num = |n: u32| n.to_string().into_bytes();
    match event {
        Event::Accepted { conn, from } => {
            (vec![b"accepted".to_vec(), num(conn), num(from)], Vec::new())
        }
        Event::Request { conn, from, msg } => {
            let mut out = vec![b"request".to_vec(), num(conn), num(from)];
            let body = message_fields(msg, &mut out);
            (out, body)
        }
        Event::Response { conn, msg } => {
            let mut out = vec![b"response".to_vec(), num(conn)];
            let body = message_fields(msg, &mut out);
            (out, body)
        }
        Event::Drained { id } => (vec![b"drained".to_vec(), num(id)], Vec::new()),
        Event::Closed { conn } => (vec![b"closed".to_vec(), num(conn)], Vec::new()),
        Event::Failed { id, errno } => {
            let code: &[u8] = match errno {
                0 => b"",
                -1 => b"HPE",
                e => errno_code(e).as_bytes(),
            };
            let out = vec![
                b"failed".to_vec(),
                num(id),
                code.to_vec(),
                errno.to_string().into_bytes(),
            ];
            (out, Vec::new())
        }
    }
}

/// Push a message's start line, keep-alive, body length and fields;
/// answer its body.
fn message_fields(msg: Message, out: &mut Vec<Vec<u8>>) -> Vec<u8> {
    let [a, b, version] = msg.start;
    out.extend([a, b, version]);
    out.push(if msg.keep_alive {
        b"1".to_vec()
    } else {
        Vec::new()
    });
    out.push(msg.body.len().to_string().into_bytes());
    for (name, value) in msg.headers {
        out.push(name);
        out.push(value);
    }
    msg.body
}

/// The name Node gives a socket errno.
pub fn errno_code(e: i32) -> &'static str {
    use torajs_syscall::net::{EADDRINUSE, ECONNREFUSED, ECONNRESET, EINPROGRESS};
    match e {
        ECONNREFUSED => "ECONNREFUSED",
        ECONNRESET => "ECONNRESET",
        EADDRINUSE => "EADDRINUSE",
        EINPROGRESS => "EINPROGRESS",
        32 => "EPIPE",
        e => torajs_syscall::spawn::errno_name(e).map_or("UNKNOWN", |(code, _)| code),
    }
}
