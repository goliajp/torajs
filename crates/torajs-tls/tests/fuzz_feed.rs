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
//!   between, and now and then the protected bytes mutated too. The
//!   handshake may complete only when the records through the original
//!   `Finished` arrive unchanged and in order, with nothing but dummy
//!   `change_cipher_spec` records between whole messages; it must when,
//!   besides, nothing follows and the receive buffer holds every record.
//!   A quarter of the cases check the certificate with
//!   `torajs_x509::Verifier`, the trace certificate its own anchor.
//! - `traffic`: the flight unmutated, then post-handshake records under
//!   the trace's server application key, moved to its next generation
//!   after each `KeyUpdate`: tickets, application data, key updates,
//!   alerts and random handshake messages, mutated. The application data
//!   handed out is a prefix of what the server sent before anything that
//!   ends the reading side: an alert, a record the client must refuse, a
//!   changed protected record. When every record arrives as sent and
//!   none leaves the outcome open, it is all of that data.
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
#[path = "common/model.rs"]
mod model;
#[path = "common/mutate.rs"]
mod mutate;
#[path = "common/plan.rs"]
mod plan;
#[path = "common/sealer.rs"]
mod sealer;
#[path = "common/stages.rs"]
mod stages;

use std::cell::Cell;
use std::collections::BTreeMap;
use std::panic::{self, AssertUnwindSafe};
use std::sync::Arc;
use std::time::{Duration, Instant};

use common::hex;
use drive::Outcome;
use mutate::Rng;
use stages::{Demand, flight_stage, plain_stage, traffic_stage};
use torajs_tls::Error;

include!("data/rfc8448_s3.rs");
include!("data/rfc8448_s3_keys.rs");

const DEFAULT_SEED: u64 = 0x7a3f_2026_1102_0001;
/// Cases of a run without `TORAJS_TLS_FUZZ_SECS`: a few seconds in
/// either profile, the debug one being about fifteen times slower.
const DEFAULT_CASES: u64 = if cfg!(debug_assertions) { 1000 } else { 3000 };

/// The seed of case `i` of a run seeded with `seed`.
fn case_seed(seed: u64, i: u64) -> u64 {
    let mut r = Rng::new(seed ^ i.wrapping_mul(0x9e37_79b9_7f4a_7c15));
    r.next_u64()
}

fn run_case(case: u64) -> (&'static str, Outcome, Demand) {
    let mut rng = Rng::new(case);
    let (stage, (out, demand)) = match rng.below(3) {
        0 => ("plain", plain_stage(&mut rng)),
        1 => ("flight", flight_stage(&mut rng)),
        _ => ("traffic", traffic_stage(&mut rng)),
    };
    (stage, out, demand)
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

/// The sealer derives its keys apart from the crate: the trace's server
/// application keys, and the next generation of the client's secret
/// (§7.2) as an independent HKDF implementation computes it.
#[test]
fn sealer_derives_the_trace_keys() {
    let (key, iv) = sealer::traffic_key(&hex(SERVER_AP_TRAFFIC));
    assert_eq!((key, iv), (hex(SERVER_AP_KEY), hex(SERVER_AP_IV)));
    assert_eq!(
        sealer::expand_label(&hex(CLIENT_AP_TRAFFIC), "traffic upd", 32),
        hex("fcdfcc72725aaee48bf64e4fd8b749cdbdbab39d90da0b26e2245ca6ea167207")
    );
}

thread_local! {
    static CURRENT: Cell<u64> = const { Cell::new(0) };
}

type Hook = Box<dyn Fn(&panic::PanicHookInfo<'_>) + Sync + Send + 'static>;

/// What a run saw.
#[derive(Default)]
struct Tally {
    cases: u64,
    acks: u64,
    done: u64,
    crashes: Vec<u64>,
    results: BTreeMap<String, u64>,
}

impl Tally {
    fn add(&mut self, stage: &str, out: &Outcome, demand: Demand) {
        self.acks += out.acks;
        self.done += u64::from(out.handshake_done);
        let end = match out.error {
            None => "no error".to_owned(),
            Some(Error::PeerAlert(_)) => "PeerAlert(_)".to_owned(),
            Some(e) => format!("{e:?}"),
        };
        *self.results.entry(format!("{stage}: {end}")).or_default() += 1;
        if demand != Demand::None {
            let key = format!("{stage}: demanded {demand:?}");
            *self.results.entry(key).or_default() += 1;
        }
    }
}

/// Runs cases from `seed` until `budget` runs out, or `DEFAULT_CASES`
/// without one; stops early after 20 crashes.
fn run(seed: u64, budget: Option<Duration>, start: Instant) -> Tally {
    let mut t = Tally::default();
    loop {
        match budget {
            Some(b) if start.elapsed() >= b => break,
            None if t.cases >= DEFAULT_CASES => break,
            _ => {}
        }
        let case = case_seed(seed, t.cases);
        CURRENT.with(|c| c.set(case));
        t.cases += 1;
        match panic::catch_unwind(AssertUnwindSafe(|| run_case(case))) {
            Ok((stage, out, demand)) => t.add(stage, &out, demand),
            Err(_) => t.crashes.push(case),
        }
        if t.crashes.len() >= 20 {
            break;
        }
    }
    t
}

#[test]
fn feed_survives_mutated_records() {
    if let Some(case) = env_u64("TORAJS_TLS_FUZZ_CASE") {
        let (stage, out, demand) = run_case(case);
        println!("case {case:#x}: {stage} {demand:?} {out:?}");
        return;
    }
    let seed = env_u64("TORAJS_TLS_FUZZ_SEED").unwrap_or(DEFAULT_SEED);
    let budget = env_u64("TORAJS_TLS_FUZZ_SECS").map(Duration::from_secs);
    let previous: Arc<Hook> = Arc::new(panic::take_hook());
    let chained = Arc::clone(&previous);
    panic::set_hook(Box::new(move |info| {
        eprintln!("panic in case {:#x}", CURRENT.with(Cell::get));
        chained(info);
    }));
    let start = Instant::now();
    let t = run(seed, budget, start);
    // dropping this run's hook drops its share of the previous one
    drop(panic::take_hook());
    match Arc::try_unwrap(previous) {
        Ok(hook) => panic::set_hook(hook),
        Err(_) => unreachable!("the panic hook is still shared"),
    }
    println!(
        "fuzz_feed seed={seed:#x} cases={} recv_ack_calls={} handshakes_done={} crashes={} \
         elapsed={:.1}s",
        t.cases,
        t.acks,
        t.done,
        t.crashes.len(),
        start.elapsed().as_secs_f64()
    );
    for (what, n) in &t.results {
        println!("  {n:>9}  {what}");
    }
    assert!(t.crashes.is_empty(), "crashing cases: {:#x?}", t.crashes);
}
