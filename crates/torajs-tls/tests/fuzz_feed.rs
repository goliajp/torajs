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
//! The server side mirrors the three stages with the records of one
//! client, recorded against a server that asks for a certificate: its
//! `ClientHello`, its second flight with a certificate (`Certificate`,
//! `CertificateVerify`, `Finished`) or with an empty `Certificate`, and
//! its records after the handshake, handed to a server `Connection` in
//! the required or the optional mode. `plain` uses a server seeded apart
//! from the recording, so no handshake may complete; `flight` and
//! `traffic` one seeded the same, so the recorded keys are the server's.
//! A server that requires a certificate must complete only with the
//! flight that carries one, and must fail on the flight without one.
//!
//! Every case checks that nothing panics, that a failed connection keeps
//! its error and refuses everything after, and the oracles above.
//!
//! `cargo test --release -p torajs-tls --test fuzz_feed -- --nocapture`
//! runs a short fixed-seed pass of each side; `TORAJS_TLS_FUZZ_SECS=<n>`
//! runs each for `n` seconds, `TORAJS_TLS_FUZZ_SEED=<u64>` changes the
//! seed, and `TORAJS_TLS_FUZZ_CASE=<u64>` replays one case of the side a
//! test filter picks without catching its panic.

#![allow(dead_code)]

#[path = "common/client_auth.rs"]
mod client_auth;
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
#[path = "common/server.rs"]
mod server;
#[path = "common/server_stages.rs"]
mod server_stages;
#[path = "common/stages.rs"]
mod stages;
#[path = "common/stepped.rs"]
mod stepped;

use std::cell::Cell;
use std::collections::BTreeMap;
use std::panic::{self, AssertUnwindSafe};
use std::sync::{Arc, Mutex};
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

type Case = fn(u64) -> (&'static str, Outcome, Demand);

fn client_case(case: u64) -> (&'static str, Outcome, Demand) {
    let mut rng = Rng::new(case);
    let (stage, (out, demand)) = match rng.below(3) {
        0 => ("plain", plain_stage(&mut rng)),
        1 => ("flight", flight_stage(&mut rng)),
        _ => ("traffic", traffic_stage(&mut rng)),
    };
    (stage, out, demand)
}

fn server_case(case: u64) -> (&'static str, Outcome, Demand) {
    let mut rng = Rng::new(case);
    let (stage, (out, demand)) = match rng.below(3) {
        0 => ("server plain", server_stages::plain_stage(&mut rng)),
        1 => ("server flight", server_stages::flight_stage(&mut rng)),
        _ => ("server traffic", server_stages::traffic_stage(&mut rng)),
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

/// The panic hook is the process's: tests that run in one process take
/// turns at replacing it.
static HOOK: Mutex<()> = Mutex::new(());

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
fn run(case_fn: Case, seed: u64, budget: Option<Duration>, start: Instant) -> Tally {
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
        match panic::catch_unwind(AssertUnwindSafe(|| case_fn(case))) {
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
    fuzz("fuzz_feed", client_case);
}

#[test]
fn server_feed_survives_mutated_records() {
    fuzz("fuzz_feed server", server_case);
}

/// The recording the server side builds on: the flight with a
/// certificate completes a fresh server in either mode, the flight
/// without one only in the optional mode.
#[test]
fn server_script_completes() {
    let sc = &*server_stages::SCRIPT;
    for (required, with_cert) in [(true, true), (false, true), (false, false), (true, false)] {
        let originals = if with_cert {
            &sc.with_cert
        } else {
            &sc.without_cert
        };
        let mut sealer = sealer::Sealer::from_secret(&sc.hs_secret);
        let flight = sealer.seal(&[originals.concat(), vec![22]].concat());
        let check = if required {
            torajs_tls::server::ClientCheck::required(server_stages::AcceptAny, server::NOW)
        } else {
            torajs_tls::server::ClientCheck::optional(server_stages::AcceptAny, server::NOW)
        };
        let (mut r, mut s) = (vec![0; 1 << 15], vec![0; 1 << 15]);
        let mut c = torajs_tls::server::Connection::with_client_check(
            server::server_config(server::Kind::P256),
            check,
            &mut server::Counter(2),
            server::CPU,
            &mut r,
            &mut s,
        )
        .unwrap();
        let hello = conn::plain_record(22, &sc.hello);
        let result = client_auth::feed(&mut c, &[hello, flight].concat());
        if with_cert || !required {
            assert_eq!(result, Ok(()));
            assert!(!c.is_handshaking());
        } else {
            assert!(result.is_err());
        }
    }
}

fn fuzz(name: &str, case_fn: Case) {
    if let Some(case) = env_u64("TORAJS_TLS_FUZZ_CASE") {
        let (stage, out, demand) = case_fn(case);
        println!("case {case:#x}: {stage} {demand:?} {out:?}");
        return;
    }
    let seed = env_u64("TORAJS_TLS_FUZZ_SEED").unwrap_or(DEFAULT_SEED);
    let budget = env_u64("TORAJS_TLS_FUZZ_SECS").map(Duration::from_secs);
    // a test that panicked while holding it left the hook as it was
    let _turn = HOOK.lock().unwrap_or_else(|e| e.into_inner());
    let previous: Arc<Hook> = Arc::new(panic::take_hook());
    let chained = Arc::clone(&previous);
    panic::set_hook(Box::new(move |info| {
        eprintln!("panic in case {:#x}", CURRENT.with(Cell::get));
        chained(info);
    }));
    let start = Instant::now();
    let t = run(case_fn, seed, budget, start);
    // dropping this run's hook drops its share of the previous one
    drop(panic::take_hook());
    match Arc::try_unwrap(previous) {
        Ok(hook) => panic::set_hook(hook),
        Err(_) => unreachable!("the panic hook is still shared"),
    }
    println!(
        "{name} seed={seed:#x} cases={} recv_ack_calls={} handshakes_done={} crashes={} \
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
