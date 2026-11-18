// the three stages of the fuzz driver; a test crate takes it with
// `#[path = "common/stages.rs"] mod stages;` after `common`, `conn`,
// `drive`, `flight`, `mutate`, `sealer` and `plan`
#![allow(dead_code)]

use torajs_tls::client::{Connection, RECOMMENDED_BUFFER_LEN, ServerCertVerifier, ServerCheck};
use torajs_tls::{MIN_BUFFER_LEN, torajs_x509};
use torajs_x509::{Cert, ServerName, TrustAnchor, UnixTime, Verifier};

use crate::common::hex;
use crate::conn::{CPU, plain_record};
use crate::drive::{Outcome, drive};
use crate::flight::{AcceptAll, NOW, trace_cert, trace_config, trace_flight, trace_hello};
use crate::model::{Expect, post_handshake_record};
use crate::mutate::{Rng, mutate};
use crate::plan::{Sealed, flight, follow, lay_out};
use crate::sealer::Sealer;

include!("../data/rfc8448_s3.rs");
include!("../data/rfc8448_s3_keys.rs");

const HRR_RANDOM: &str = "cf21ad74e59a6111be1d8c021e65b891c2a211167abb8c5e079e09e2c8a8339c";

/// Which of the oracles that demand an outcome applied to a case.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Demand {
    None,
    /// The handshake had to complete.
    Finish,
    /// The application data handed out had to be all that was sent.
    AllData,
    /// The handshake had to fail: a server that requires a certificate
    /// got an empty one.
    Refuse,
}

fn hello_retry_record() -> Vec<u8> {
    let mut body = hex("0303");
    body.extend(hex(HRR_RANDOM));
    body.extend(hex("00 1301 00 000c 002b00020304 003300020017"));
    let mut message = vec![2, 0, 0, body.len() as u8];
    message.extend(body);
    plain_record(22, &message)
}

pub fn plain_stage(rng: &mut Rng) -> (Outcome, Demand) {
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
    (out, Demand::None)
}

/// Checks the trace's chain with `torajs_x509::Verifier`, the trace
/// certificate its own anchor. The certificate names no DNS name (only
/// "rsa" in its subject), so no chain of it is valid for "server" (RFC
/// 9525 §6): a chain refused for the name alone stands in for a valid
/// one, and must be the trace's own certificate.
struct TraceChain<'t> {
    verifier: Verifier<'t>,
    cert: &'t [u8],
}

impl ServerCertVerifier for TraceChain<'_> {
    fn verify_server_cert<'a>(
        &self,
        end_entity: &Cert<'a>,
        intermediates: &[&'a [u8]],
        server_name: &ServerName<'_>,
        now: UnixTime,
    ) -> Result<(), torajs_tls::Rejection> {
        let result = self
            .verifier
            .verify_server_cert(end_entity, intermediates, server_name, now);
        match result {
            Err(torajs_x509::Error::CertNotValidForName) => {
                let trace = Cert::parse(self.cert).unwrap();
                assert_eq!(
                    parts(end_entity),
                    parts(&trace),
                    "a changed certificate chains to the trace's"
                );
                Ok(())
            }
            Ok(_) => panic!("a chain of the trace certificate is valid for {server_name:?}"),
            Err(e) => Err(e.into()),
        }
    }
}

/// What a signature covers in a certificate, and the signature.
fn parts<'a>(c: &Cert<'a>) -> (&'a [u8], &'a [u8], &'a [u8]) {
    (c.tbs(), c.signature_algorithm(), c.signature())
}

pub fn flight_stage(rng: &mut Rng) -> (Outcome, Demand) {
    let x509 = rng.chance(1, 4);
    let mutating = rng.chance(7, 8);
    let fl = flight(rng, mutating, x509);
    let mut stream = lay_out(rng, &fl.sealed, true);
    if rng.chance(1, 8) {
        mutate(rng, &mut stream, &[], 2);
    }
    let (mut r, mut s) = buffers(rng);
    let recv = r.len();
    let out = if x509 {
        let der = trace_cert();
        let anchors = [TrustAnchor::from_cert_der(&der).unwrap()];
        let verifier = TraceChain {
            verifier: Verifier::new(&anchors),
            cert: &der,
        };
        let flight = trace_flight(trace_config(), verifier, NOW);
        let mut c = Connection::from_flight(flight, CPU, &mut r, &mut s).unwrap();
        drive(&mut c, &stream, rng)
    } else {
        let flight = trace_flight(trace_config(), AcceptAll, NOW);
        let mut c = Connection::from_flight(flight, CPU, &mut r, &mut s).unwrap();
        drive(&mut c, &stream, rng)
    };
    let f = follow(&stream, &fl.sealed);
    if out.handshake_done {
        assert!(
            fl.may_finish(&f),
            "the handshake completed over {f:?}: {out:?}"
        );
    }
    // whatever follows the server's Finished may end the connection
    // before the caller sees the handshake complete
    let last = fl.finished.is_some_and(|i| f.matched == i + 1 && f.whole);
    if last && fl.must_finish(&f, recv) {
        assert!(
            out.handshake_done,
            "the handshake did not complete: {out:?}"
        );
        return (out, Demand::Finish);
    }
    (out, Demand::None)
}

pub fn traffic_stage(rng: &mut Rng) -> (Outcome, Demand) {
    let mut fl = flight(rng, false, false);
    let mut stream = lay_out(rng, &fl.sealed, false);
    let mut sealed = std::mem::take(&mut fl.sealed);
    // the application data the client may hand out after each record
    let mut data_after = vec![0; sealed.len()];
    let mut sealer = Sealer::from_secret(&hex(SERVER_AP_TRAFFIC));
    let nst = hex(SERVER_NST_PAYLOAD);
    let mut expect = Expect::new(&nst);
    for _ in 0..rng.range(1, 6) {
        let record = post_handshake_record(rng, &nst);
        let bytes = sealer.seal(&record);
        if expect.record(&record) {
            sealer.update();
        }
        stream.extend_from_slice(&bytes);
        let ccs_after = false;
        sealed.push(Sealed { bytes, ccs_after });
        data_after.push(expect.data.len());
    }
    if rng.chance(1, 8) {
        mutate(rng, &mut stream, &[], 2);
    }
    let (mut r, mut s) = buffers(rng);
    let recv = r.len();
    let flight = trace_flight(trace_config(), AcceptAll, NOW);
    let mut c = Connection::from_flight(flight, CPU, &mut r, &mut s).unwrap();
    let out = drive(&mut c, &stream, rng);

    let f = follow(&stream, &sealed);
    let may = if fl.may_finish(&f) {
        data_after[f.matched - 1]
    } else {
        0
    };
    assert!(
        expect.data[..may].starts_with(&out.app_data),
        "application data handed out that the server did not send: {f:?} {out:?}"
    );
    let all = f.matched == sealed.len() && f.whole;
    if all && expect.certain && fl.must_finish(&f, recv) {
        assert_eq!(out.app_data, expect.data, "{out:?}");
        return (out, Demand::AllData);
    }
    (out, Demand::None)
}

fn buffers(rng: &mut Rng) -> (Vec<u8>, Vec<u8>) {
    let recv = if rng.chance(1, 4) {
        MIN_BUFFER_LEN
    } else {
        RECOMMENDED_BUFFER_LEN
    };
    (vec![0; recv], vec![0; MIN_BUFFER_LEN])
}
