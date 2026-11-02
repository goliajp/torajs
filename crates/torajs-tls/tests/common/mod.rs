// shared by several test crates; each uses only part of it
#![allow(dead_code)]

use std::collections::VecDeque;

use torajs_crypto::rand::{EntropyError, EntropySource};
use torajs_tls::codec::Reader;

/// Decodes a hex string; whitespace is skipped.
pub fn hex(s: &str) -> Vec<u8> {
    let digits: Vec<u8> = s.bytes().filter(|b| !b.is_ascii_whitespace()).collect();
    assert_eq!(digits.len() % 2, 0, "odd number of hex digits");
    digits
        .chunks(2)
        .map(|pair| u8::from_str_radix(std::str::from_utf8(pair).unwrap(), 16).unwrap())
        .collect()
}

/// Decodes a hex string of exactly `N` bytes.
pub fn hex_array<const N: usize>(s: &str) -> [u8; N] {
    hex(s).try_into().unwrap()
}

/// Hands out fixed bytes in order and records the size of every request.
pub struct Script {
    pub bytes: VecDeque<u8>,
    pub requests: Vec<usize>,
    pub fail_at: Option<usize>,
}

impl Script {
    pub fn new(parts: &[&[u8]]) -> Self {
        Script {
            bytes: parts.concat().into(),
            requests: Vec::new(),
            fail_at: None,
        }
    }
}

impl EntropySource for Script {
    fn fill(&mut self, buf: &mut [u8]) -> Result<(), EntropyError> {
        if self.fail_at == Some(self.requests.len()) {
            return Err(EntropyError);
        }
        self.requests.push(buf.len());
        for b in buf {
            *b = self.bytes.pop_front().ok_or(EntropyError)?;
        }
        Ok(())
    }
}

/// One extension of a hello message: its type and its data.
pub type Ext = (u16, Vec<u8>);

/// Splits a `ClientHello` (`msg_type` 1) or `ServerHello` (2) handshake
/// message into the part before the extensions and the extensions.
pub fn split(message: &[u8]) -> (Vec<u8>, Vec<Ext>) {
    let mut r = Reader::new(message);
    let msg_type = r.read_u8().unwrap();
    assert!(msg_type == 1 || msg_type == 2);
    let body = r.read_u24_prefixed().unwrap();
    r.finish().unwrap();
    let mut r = Reader::new(body);
    r.read_bytes(2 + 32).unwrap();
    r.read_u8_prefixed().unwrap();
    if msg_type == 1 {
        r.read_u16_prefixed().unwrap();
        r.read_u8_prefixed().unwrap();
    } else {
        r.read_bytes(3).unwrap();
    }
    let head_len = body.len() - r.remaining();
    let mut exts = Reader::new(r.read_u16_prefixed().unwrap());
    r.finish().unwrap();
    let mut out = Vec::new();
    while !exts.is_empty() {
        let ty = exts.read_u16().unwrap();
        out.push((ty, exts.read_u16_prefixed().unwrap().to_vec()));
    }
    (body[..head_len].to_vec(), out)
}

/// The inverse of [`split`] for a message of type `msg_type`.
pub fn join_typed(msg_type: u8, head: &[u8], exts: &[Ext]) -> Vec<u8> {
    let mut ext_bytes = Vec::new();
    for (ty, data) in exts {
        ext_bytes.extend_from_slice(&ty.to_be_bytes());
        ext_bytes.extend_from_slice(&(data.len() as u16).to_be_bytes());
        ext_bytes.extend_from_slice(data);
    }
    let mut body = head.to_vec();
    body.extend_from_slice(&(ext_bytes.len() as u16).to_be_bytes());
    body.extend_from_slice(&ext_bytes);
    let mut message = vec![msg_type];
    message.extend_from_slice(&(body.len() as u32).to_be_bytes()[1..]);
    message.extend_from_slice(&body);
    message
}

/// The inverse of [`split`] for a `ClientHello`.
pub fn join(head: &[u8], exts: &[Ext]) -> Vec<u8> {
    join_typed(1, head, exts)
}

/// Keeps the two-byte entries of a `uint16`-prefixed list that `keep`
/// accepts; returns the new list and the dropped entries.
pub fn filter_u16_list(data: &[u8], keep: impl Fn(u16) -> bool) -> (Vec<u8>, Vec<u16>) {
    let mut r = Reader::new(data);
    let list = r.read_u16_prefixed().unwrap();
    r.finish().unwrap();
    let (mut kept, mut dropped) = (Vec::new(), Vec::new());
    for pair in list.chunks(2) {
        let code = u16::from_be_bytes([pair[0], pair[1]]);
        if keep(code) {
            kept.extend_from_slice(pair);
        } else {
            dropped.push(code);
        }
    }
    let mut out = (kept.len() as u16).to_be_bytes().to_vec();
    out.extend_from_slice(&kept);
    (out, dropped)
}
