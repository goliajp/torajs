//! Random mutations of the server's bytes of the captured TLS 1.2
//! handshakes, handed to a client `Connection` in random pieces: nothing
//! may panic, a failed connection keeps its error and refuses everything
//! after, and only an unchanged handshake completes.
//!
//! `TORAJS_TLS_FUZZ_CASES=<n>` runs `n` cases per capture instead of 200,
//! `TORAJS_TLS_FUZZ_SEED=<u64>` changes the seed.
#![cfg(feature = "tls12")]

#[path = "common/capture12.rs"]
mod capture12;
mod common;
#[path = "common/conn.rs"]
mod conn;

use capture12::{Buffers, CAPTURES, anchors, client, records};
use common::hex;
use conn::drain;

struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    fn below(&mut self, n: usize) -> usize {
        (self.next() % n.max(1) as u64) as usize
    }
}

fn env(name: &str, default: u64) -> u64 {
    std::env::var(name)
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(default)
}

/// The server's bytes, changed in one of several ways.
fn mutate(rng: &mut Rng, server: &[u8]) -> (Vec<u8>, bool) {
    let mut out = server.to_vec();
    match rng.below(5) {
        0 => return (out, false),
        1 => {
            let at = rng.below(out.len());
            out[at] ^= 1 << rng.below(8);
        }
        2 => out.truncate(rng.below(out.len())),
        3 => {
            let at = rng.below(out.len());
            let junk: Vec<u8> = (0..rng.below(16) + 1).map(|_| rng.next() as u8).collect();
            out.splice(at..at, junk);
        }
        _ => {
            // a record repeated or dropped
            let recs = records(server);
            let pick = rng.below(recs.len());
            let mut rebuilt = Vec::new();
            for (i, (ty, content)) in recs.iter().enumerate() {
                let record = conn::plain_record(*ty, content);
                if i != pick || rng.below(2) == 0 {
                    rebuilt.extend_from_slice(&record);
                }
                if i == pick {
                    rebuilt.extend_from_slice(&record);
                }
            }
            out = rebuilt;
        }
    }
    let changed = out != server;
    (out, changed)
}

#[test]
fn mutated_tls12_flights_never_panic() {
    let cases = env("TORAJS_TLS_FUZZ_CASES", 200);
    let mut rng = Rng(env("TORAJS_TLS_FUZZ_SEED", 0x7e57_1212) | 1);
    for capture in CAPTURES {
        let server = hex(capture.server_handshake);
        for case in 0..cases {
            let (bytes, changed) = mutate(&mut rng, &server);
            let anchors = anchors();
            let mut buffers = Buffers::new();
            let mut c = client(&anchors, &mut buffers);
            drain(&mut c);
            let mut result = Ok(());
            let mut rest = &bytes[..];
            while !rest.is_empty() && result.is_ok() {
                let n = (rng.below(600) + 1).min(rest.len()).min(c.recv_buf().len());
                if n == 0 {
                    break;
                }
                c.recv_buf()[..n].copy_from_slice(&rest[..n]);
                result = c.recv_ack(n);
                rest = &rest[n..];
                drain(&mut c);
            }
            match result {
                Err(e) => {
                    assert_eq!(c.error(), Some(e), "{} case {case}", capture.name);
                    assert!(c.recv_buf().is_empty());
                    assert_eq!(c.write_plain().err(), Some(e));
                    assert!(changed, "{} case {case}: {e:?}", capture.name);
                }
                Ok(()) if !changed => assert!(!c.is_handshaking(), "{} case {case}", capture.name),
                Ok(()) => {}
            }
        }
    }
}
