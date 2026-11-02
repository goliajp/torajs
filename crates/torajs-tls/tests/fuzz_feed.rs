//! Random mutations of the server's records of RFC 8448 §3, handed to a
//! client `Connection` through `recv_buf` / `recv_ack`.
//!
//! Three stages, picked per case:
//!
//! - `plain`: a fresh connection after its `ClientHello` gets the
//!   unprotected records (`ServerHello`, a `HelloRetryRequest`,
//!   `change_cipher_spec`, alerts) and the trace's protected ones,
//!   reordered and mutated byte by byte. The keys cannot match the trace,
//!   so the handshake never completes.
//! - `flight`: a connection past the trace's `ServerHello` gets the
//!   server's encrypted flight with its messages mutated, then fragmented
//!   into records with random inner types and padding, protected under the
//!   trace's server handshake key, with `change_cipher_spec` records in
//!   between. The handshake completes only when the messages are intact.
//! - `traffic`: the intact flight, then post-handshake records under the
//!   trace's server application key: tickets, application data, key
//!   updates, alerts and random handshake messages, mutated. The
//!   application data handed out is always a prefix of what was sent.
//!
//! Every case checks that nothing panics, that a failed connection keeps
//! its error and refuses everything after, and the oracles above.
//!
//! `cargo test --release -p torajs-tls --test fuzz_feed -- --nocapture`
//! runs a short fixed-seed pass; `TORAJS_TLS_FUZZ_SECS=<n>` runs for `n`
//! seconds, `TORAJS_TLS_FUZZ_SEED=<u64>` changes the seed, and
//! `TORAJS_TLS_FUZZ_CASE=<u64>` replays one case without catching its
//! panic.

#![allow(dead_code)]

mod common;
#[path = "common/conn.rs"]
mod conn;
#[path = "common/drive.rs"]
mod drive;
#[path = "common/flight.rs"]
mod flight;
#[path = "common/mutate.rs"]
mod mutate;
#[path = "common/stages.rs"]
mod stages;

use std::cell::Cell;
use std::collections::BTreeMap;
use std::panic::{self, AssertUnwindSafe};
use std::time::{Duration, Instant};

use drive::Outcome;
use mutate::Rng;
use stages::{flight_stage, plain_stage, traffic_stage};
use torajs_tls::Error;

const DEFAULT_SEED: u64 = 0x7a3f_2026_1102_0001;
const DEFAULT_CASES: u64 = 3000;

/// The seed of case `i` of a run seeded with `seed`.
fn case_seed(seed: u64, i: u64) -> u64 {
    let mut r = Rng::new(seed ^ i.wrapping_mul(0x9e37_79b9_7f4a_7c15));
    r.next_u64()
}

fn run_case(case: u64) -> (&'static str, Outcome) {
    let mut rng = Rng::new(case);
    let (stage, (out, _)) = match rng.below(3) {
        0 => ("plain", plain_stage(&mut rng)),
        1 => ("flight", flight_stage(&mut rng)),
        _ => ("traffic", traffic_stage(&mut rng)),
    };
    (stage, out)
}

fn env_u64(name: &str) -> Option<u64> {
    std::env::var(name).ok().map(|v| {
        let v = v.trim();
        match v.strip_prefix("0x") {
            Some(h) => u64::from_str_radix(h, 16).unwrap(),
            None => v.parse().unwrap(),
        }
    })
}

thread_local! {
    static CURRENT: Cell<u64> = const { Cell::new(0) };
}

#[test]
fn feed_survives_mutated_records() {
    if let Some(case) = env_u64("TORAJS_TLS_FUZZ_CASE") {
        let (stage, out) = run_case(case);
        println!("case {case:#x}: {stage} {out:?}");
        return;
    }
    let seed = env_u64("TORAJS_TLS_FUZZ_SEED").unwrap_or(DEFAULT_SEED);
    let budget = env_u64("TORAJS_TLS_FUZZ_SECS").map(Duration::from_secs);
    let default_hook = panic::take_hook();
    panic::set_hook(Box::new(move |info| {
        eprintln!("panic in case {:#x}", CURRENT.with(Cell::get));
        default_hook(info);
    }));

    let start = Instant::now();
    let (mut cases, mut acks, mut done) = (0u64, 0u64, 0u64);
    let mut crashes = Vec::new();
    let mut results: BTreeMap<String, u64> = BTreeMap::new();
    loop {
        match budget {
            Some(b) if start.elapsed() >= b => break,
            None if cases >= DEFAULT_CASES => break,
            _ => {}
        }
        let case = case_seed(seed, cases);
        CURRENT.with(|c| c.set(case));
        cases += 1;
        match panic::catch_unwind(AssertUnwindSafe(|| run_case(case))) {
            Ok((stage, out)) => {
                acks += out.acks;
                done += u64::from(out.handshake_done);
                let end = match out.error {
                    None => "no error".to_owned(),
                    Some(Error::PeerAlert(_)) => "PeerAlert(_)".to_owned(),
                    Some(e) => format!("{e:?}"),
                };
                *results.entry(format!("{stage}: {end}")).or_default() += 1;
            }
            Err(_) => crashes.push(case),
        }
        if crashes.len() >= 20 {
            break;
        }
    }
    let _ = panic::take_hook();
    println!(
        "fuzz_feed seed={seed:#x} cases={cases} recv_ack_calls={acks} handshakes_done={done} \
         crashes={} elapsed={:.1}s",
        crashes.len(),
        start.elapsed().as_secs_f64()
    );
    for (what, n) in &results {
        println!("  {n:>9}  {what}");
    }
    assert!(crashes.is_empty(), "crashing cases: {crashes:#x?}");
}
