// the three stages of the fuzz driver and the records they build; a test
// crate takes it with `#[path = "common/stages.rs"] mod stages;` after
// `common`, `conn`, `drive`, `flight` and `mutate`
#![allow(dead_code)]

use torajs_crypto::Aead;
use torajs_crypto::gcm::Aes128Gcm;
use torajs_tls::client::{Connection, RECOMMENDED_BUFFER_LEN, ServerCheck};
use torajs_tls::{MIN_BUFFER_LEN, torajs_x509};

use crate::common::{hex, hex_array};
use crate::conn::{CPU, plain_record};
use crate::drive::{Outcome, drive};
use crate::flight::{AcceptAll, NOW, server_messages, trace_config, trace_flight, trace_hello};
use crate::mutate::{Rng, mutate};

include!("../data/rfc8448_s3.rs");

const HRR_RANDOM: &str = "cf21ad74e59a6111be1d8c021e65b891c2a211167abb8c5e079e09e2c8a8339c";

/// Protects records under one traffic key and IV, sequence numbers from 0.
struct Sealer {
    key: Aes128Gcm,
    iv: [u8; 12],
    seq: u64,
}

impl Sealer {
    fn new(key: &str, iv: &str) -> Self {
        Sealer {
            key: Aes128Gcm::new(&hex_array(key), CPU),
            iv: hex_array(iv),
            seq: 0,
        }
    }

    /// One record around `inner`, a `TLSInnerPlaintext` as given.
    fn seal(&mut self, inner: &[u8]) -> Vec<u8> {
        let len = inner.len() + 16;
        let header = [23, 3, 3, (len >> 8) as u8, len as u8];
        let mut nonce = self.iv;
        for (n, s) in nonce[4..].iter_mut().zip(self.seq.to_be_bytes()) {
            *n ^= s;
        }
        self.seq += 1;
        let mut body = inner.to_vec();
        let tag = self.key.seal(&nonce, &header, &mut body).unwrap();
        [&header[..], &body, &tag].concat()
    }
}

/// `content` with its content type and random padding; now and then an
/// unusual type, or no non-zero byte at all.
fn inner(rng: &mut Rng, content: &[u8], content_type: u8) -> Vec<u8> {
    let mut out = content.to_vec();
    let ty = match rng.below(40) {
        0 => rng.byte(),
        1 => 0,
        2 => 20,
        _ => content_type,
    };
    out.push(ty);
    let pad = match rng.below(10) {
        0 => rng.range(1, 64),
        1 => rng.range(0, 1 << 14),
        _ => 0,
    };
    out.resize(out.len() + pad, 0);
    out
}

fn ccs(rng: &mut Rng) -> Vec<u8> {
    let mut r = plain_record(20, &[1]);
    if rng.chance(1, 8) {
        mutate(rng, &mut r, &[], 2);
    }
    r
}

fn hello_retry_record() -> Vec<u8> {
    let mut body = hex("0303");
    body.extend(hex(HRR_RANDOM));
    body.extend(hex("00 1301 00 000c 002b00020304 003300020017"));
    let mut message = vec![2, 0, 0, body.len() as u8];
    message.extend(body);
    plain_record(22, &message)
}

pub fn plain_stage(rng: &mut Rng) -> (Outcome, bool) {
    let pool = [
        hex(SERVER_HELLO_RECORD),
        hello_retry_record(),
        plain_record(20, &[1]),
        plain_record(21, &[2, 40]),
        plain_record(21, &[1, 0]),
        hex(SERVER_HS_RECORD),
        hex(SERVER_NST_RECORD),
        hex(SERVER_APPDATA_RECORD),
        hex(SERVER_ALERT_RECORD),
    ];
    let mut records: Vec<Vec<u8>> = vec![pool[0].clone(), pool[5].clone()];
    for _ in 0..rng.below(4) {
        let at = rng.below(records.len() + 1);
        records.insert(at, rng.pick(&pool).clone());
    }
    if rng.chance(1, 2) {
        let at = rng.below(records.len());
        let donors: Vec<&[u8]> = pool.iter().map(Vec::as_slice).collect();
        mutate(rng, &mut records[at], &donors, 4);
    }
    let mut stream = records.concat();
    if rng.chance(1, 4) {
        mutate(rng, &mut stream, &[], 3);
    }

    let (mut r, mut s) = buffers(rng);
    let name = torajs_x509::ServerName::try_from("server").unwrap();
    let check = ServerCheck::new(AcceptAll, NOW).with_server_name(name);
    let hello = trace_hello(trace_config());
    let mut c = Connection::new(hello, check, CPU, &mut r, &mut s).unwrap();
    let out = drive(&mut c, &stream, rng);
    assert!(
        !out.handshake_done,
        "a handshake completed under keys the trace cannot have"
    );
    (out, false)
}

/// The server's flight, mutated or not, as protected records, and whether
/// the original messages reach the client intact and in order, up to a
/// record boundary: `None` when the protected bytes themselves were
/// mutated.
fn flight_records(rng: &mut Rng, mutating: bool) -> (Vec<u8>, Option<bool>) {
    let original = hex(SERVER_HS_PAYLOAD);
    let mut messages: Vec<Vec<u8>> = server_messages().to_vec();
    if mutating {
        match rng.below(5) {
            0 => {
                messages.remove(rng.below(4));
            }
            1 => {
                let at = rng.below(4);
                messages.insert(rng.below(5), messages[at].clone());
            }
            2 => messages.swap(rng.below(4), rng.below(4)),
            3 => {
                let mut m = vec![rng.byte(), 0, 0, 0];
                let n = rng.below(40);
                let body = rng.bytes(n);
                m[3] = body.len() as u8;
                m.extend(body);
                messages.insert(rng.below(5), m);
            }
            _ => {}
        }
        let at = rng.below(messages.len());
        let donors: Vec<&[u8]> = vec![&original];
        if rng.chance(3, 4) {
            mutate(rng, &mut messages[at], &donors, 4);
        }
    }
    let mut hs = messages.concat();
    if mutating && rng.chance(1, 6) {
        mutate(rng, &mut hs, &[], 3);
    }
    // the client may finish the handshake only on the original messages,
    // in handshake records, with a record ending right after `Finished`
    // (§5.1); whatever follows is not part of the flight
    let prefix_ok = hs.get(..original.len()) == Some(&original[..]);
    let (mut intact, mut types_ok, mut offset) = (false, true, 0);
    let mut sealer = Sealer::new(SERVER_HS_KEY, SERVER_HS_IV);
    let mut stream = Vec::new();
    if rng.chance(1, 2) {
        stream.extend(ccs(rng));
    }
    let mut rest = &hs[..];
    while !rest.is_empty() {
        let n = match rng.below(3) {
            0 => rest.len(),
            1 => rng.range(1, rest.len()),
            _ => rng.range(1, 64).min(rest.len()),
        };
        let record = inner(rng, &rest[..n], 22);
        if offset < original.len() {
            types_ok &= record[n] == 22;
        }
        offset += n;
        intact |= offset == original.len() && types_ok && prefix_ok;
        stream.extend(sealer.seal(&record));
        rest = &rest[n..];
        if rng.chance(1, 10) {
            stream.extend(ccs(rng));
        }
    }
    if mutating && rng.chance(1, 8) {
        // which bytes the mutation hit decides; the oracle is off for it
        mutate(rng, &mut stream, &[], 2);
        return (stream, None);
    }
    (stream, Some(intact))
}

pub fn flight_stage(rng: &mut Rng) -> (Outcome, bool) {
    let (stream, intact) = flight_records(rng, true);
    let (mut r, mut s) = buffers(rng);
    let flight = trace_flight(trace_config(), AcceptAll, NOW);
    let mut c = Connection::from_sha256_flight(flight, CPU, &mut r, &mut s).unwrap();
    let out = drive(&mut c, &stream, rng);
    if out.handshake_done && intact == Some(false) {
        panic!("the handshake completed over altered messages: {out:?}");
    }
    (out, intact == Some(true))
}

pub fn traffic_stage(rng: &mut Rng) -> (Outcome, bool) {
    let (mut stream, _) = flight_records(rng, false);
    let mut sealer = Sealer::new(SERVER_AP_KEY, SERVER_AP_IV);
    let mut sent_data = Vec::new();
    let nst = hex(SERVER_NST_PAYLOAD);
    for _ in 0..rng.range(1, 6) {
        let (mut content, ty) = match rng.below(8) {
            0 | 1 => (nst.clone(), 22),
            2 | 3 => {
                let n = rng.below(300);
                (rng.bytes(n), 23)
            }
            4 => (vec![24, 0, 0, 1, rng.below(3) as u8], 22),
            5 => (vec![1, 0], 21),
            6 => (vec![rng.byte(), rng.byte()], 21),
            _ => {
                let n = rng.below(20);
                let body = rng.bytes(n);
                let mut m = vec![rng.byte(), 0, 0, body.len() as u8];
                m.extend(body);
                (m, 22)
            }
        };
        if rng.chance(1, 3) {
            let donors: Vec<&[u8]> = vec![&nst];
            mutate(rng, &mut content, &donors, 3);
        }
        let record = inner(rng, &content, ty);
        // the content type is the last non-zero byte (§5.4)
        if let Some(end) = record.iter().rposition(|&b| b != 0)
            && record[end] == 23
        {
            sent_data.extend_from_slice(&record[..end]);
        }
        stream.extend(sealer.seal(&record));
    }
    if rng.chance(1, 8) {
        mutate(rng, &mut stream, &[], 2);
    }
    let (mut r, mut s) = buffers(rng);
    let flight = trace_flight(trace_config(), AcceptAll, NOW);
    let mut c = Connection::from_sha256_flight(flight, CPU, &mut r, &mut s).unwrap();
    let out = drive(&mut c, &stream, rng);
    assert!(
        sent_data.starts_with(&out.app_data),
        "application data handed out that the server did not send"
    );
    (out, true)
}

fn buffers(rng: &mut Rng) -> (Vec<u8>, Vec<u8>) {
    let recv = if rng.chance(1, 4) {
        MIN_BUFFER_LEN
    } else {
        RECOMMENDED_BUFFER_LEN
    };
    (vec![0; recv], vec![0; MIN_BUFFER_LEN])
}
