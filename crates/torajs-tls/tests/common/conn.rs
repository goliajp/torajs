// what the connection tests drive a Connection with; a test crate takes
// it with `#[path = "common/conn.rs"] mod conn;` after `mod common;`
#![allow(dead_code)]

use torajs_crypto::cpu::CpuFeatures;
use torajs_tls::Error;
use torajs_tls::client::{Connection, ServerCertVerifier};
use torajs_tls::record::{ContentType, RecordCipher};
use torajs_x509::{Cert, ServerName, UnixTime};

pub const CPU: CpuFeatures = CpuFeatures::compile_time();

/// Accepts every chain.
pub struct AcceptAll;

impl ServerCertVerifier for AcceptAll {
    fn verify_server_cert<'a>(
        &self,
        _: &Cert<'a>,
        _: &[&'a [u8]],
        _: &ServerName<'_>,
        _: UnixTime,
    ) -> Result<(), torajs_tls::Rejection> {
        Ok(())
    }
}

/// Hands `bytes` to the connection in pieces of at most `chunk` bytes;
/// stops at the first error.
pub fn feed_in<V: ServerCertVerifier>(
    c: &mut Connection<'_, '_, V>,
    bytes: &[u8],
    chunk: usize,
) -> Result<(), Error> {
    for piece in bytes.chunks(chunk) {
        c.recv_buf()[..piece.len()].copy_from_slice(piece);
        c.recv_ack(piece.len())?;
    }
    Ok(())
}

pub fn feed<V: ServerCertVerifier>(
    c: &mut Connection<'_, '_, V>,
    bytes: &[u8],
) -> Result<(), Error> {
    feed_in(c, bytes, bytes.len().max(1))
}

/// Takes everything the connection has to send.
pub fn drain<V: ServerCertVerifier>(c: &mut Connection<'_, '_, V>) -> Vec<u8> {
    let out = c.send_buf().to_vec();
    c.send_ack(out.len()).unwrap();
    out
}

/// Writes `data` as application data, in as many records as it takes.
pub fn write<V: ServerCertVerifier>(c: &mut Connection<'_, '_, V>, mut data: &[u8]) {
    while !data.is_empty() {
        let room = c.write_plain().unwrap();
        let n = room.len().min(data.len());
        room[..n].copy_from_slice(&data[..n]);
        c.encrypt_in_place(n).unwrap();
        data = &data[n..];
    }
}

/// Reads all the application data the connection holds.
pub fn read_all<V: ServerCertVerifier>(c: &mut Connection<'_, '_, V>) -> Vec<u8> {
    let mut out = Vec::new();
    while !c.read_plain().is_empty() {
        let data = c.read_plain().to_vec();
        c.read_ack(data.len()).unwrap();
        out.extend(data);
    }
    out
}

/// One record without protection.
pub fn plain_record(content_type: u8, content: &[u8]) -> Vec<u8> {
    let mut r = vec![content_type, 3, 3];
    r.extend_from_slice(&(content.len() as u16).to_be_bytes());
    r.extend_from_slice(content);
    r
}

/// `content` protected as one record.
pub fn seal(cipher: &mut RecordCipher, content_type: ContentType, content: &[u8]) -> Vec<u8> {
    let mut buf = vec![0u8; content.len() + 64];
    buf[5..5 + content.len()].copy_from_slice(content);
    let len = cipher
        .seal(content_type, &mut buf, content.len(), 0)
        .unwrap();
    buf.truncate(len);
    buf
}

/// Opens every record of `bytes`.
pub fn open_all(cipher: &mut RecordCipher, bytes: &[u8]) -> Vec<(ContentType, Vec<u8>)> {
    let mut out = Vec::new();
    let mut rest = bytes.to_vec();
    while !rest.is_empty() {
        let len = 5 + usize::from(u16::from_be_bytes([rest[3], rest[4]]));
        let mut record: Vec<u8> = rest.drain(..len).collect();
        let opened = cipher.open(&mut record).unwrap();
        out.push((opened.content_type(), record[opened.range()].to_vec()));
    }
    out
}
