// the server side of the fuzz driver: one client's records, recorded once
// against a server that asks for a certificate, then changed and fed to a
// fresh server `Connection` per case; a test crate takes it with
// `#[path = "common/server_stages.rs"] mod server_stages;` after
// `client_auth`, `common`, `conn`, `drive`, `model`, `mutate`, `plan`,
// `sealer`, `server`, `stages` and `stepped`
#![allow(dead_code)]

use std::sync::LazyLock;

use torajs_tls::server::{ClientCertVerifier, ClientCheck, Connection, RECOMMENDED_BUFFER_LEN};
use torajs_tls::{CipherSuite, MIN_BUFFER_LEN, Rejection, SignatureScheme};
use torajs_x509::{Cert, UnixTime, Verifier};

use crate::client_auth::{
    CLIENT_ANCHORS, CLIENT_CONTEXT, ClientKey, Counting, Hand256, P256_CERT, authed, chain,
    client_hello, drain, feed, optional, required,
};
use crate::common::hex;
use crate::conn::plain_record;
use crate::drive::{Outcome, drive};
use crate::model::{Expect, post_handshake_record};
use crate::mutate::{Rng, mutate};
use crate::plan::{Sealed, flight_of, follow, lay_out};
use crate::sealer::Sealer;
use crate::server::{CPU, Counter, Kind, NOW, client_config, server_config};
use crate::stages::Demand;

include!("../data/rfc8448_s3.rs");

/// The entropy of the server the script was recorded against: a server
/// seeded the same answers its `ClientHello` exactly as then.
const SEED: u8 = 2;

/// What one client sends to a server of `server_config(Kind::P256)` with
/// a client check, the server's randomness seeded with `SEED`.
pub struct Script {
    /// The `ClientHello`.
    pub hello: Vec<u8>,
    /// The second flight of a client with a certificate: `Certificate`,
    /// `CertificateVerify`, `Finished`.
    pub with_cert: Vec<Vec<u8>>,
    /// The second flight of a client without one: an empty
    /// `Certificate`, `Finished`.
    pub without_cert: Vec<Vec<u8>>,
    /// The client's handshake and application traffic secrets.
    pub hs_secret: Vec<u8>,
    pub app_secret: Vec<u8>,
}

pub static SCRIPT: LazyLock<Script> = LazyLock::new(record_script);

fn bufs() -> (Vec<u8>, Vec<u8>) {
    (
        vec![0; RECOMMENDED_BUFFER_LEN],
        vec![0; RECOMMENDED_BUFFER_LEN],
    )
}

fn record_script() -> Script {
    let (hello, sent) = client_hello(client_config());
    let v = Counting::new();
    let mut answers = Vec::new();
    for check in [required(&v), optional(&v)] {
        let (mut r, mut s) = bufs();
        let mut srv = authed(server_config(Kind::P256), check, &mut r, &mut s);
        feed(&mut srv, &plain_record(22, &sent)).unwrap();
        answers.push(drain(&mut srv));
    }
    assert_eq!(
        answers[0], answers[1],
        "the mode changed the server's answer"
    );

    let (mut r, mut s) = bufs();
    let mut srv = authed(server_config(Kind::P256), optional(&v), &mut r, &mut s);
    let mut hand = Hand256::start(&mut srv, hello, &sent);
    // the sealer protects with AES-128-GCM and SHA-256 only
    assert_eq!(srv.cipher_suite(), Some(CipherSuite::Aes128GcmSha256));
    assert!(!srv.hello_retried());
    let base = hand.transcript.clone();
    let certificate = hand.add(chain(&[P256_CERT]));
    let verify = hand.certificate_verify(&ClientKey::p256(), CLIENT_CONTEXT);
    let verify = hand.add(verify);
    let with_cert = vec![certificate, verify, hand.finished()];
    hand.transcript = base;
    let empty = hand.add(chain(&[]));
    let without_cert = vec![empty, hand.finished()];
    let (hs_secret, app_secret) = hand.secrets;
    Script {
        hello: sent,
        with_cert,
        without_cert,
        hs_secret,
        app_secret,
    }
}

/// Accepts every chain.
pub struct AcceptAny;

impl ClientCertVerifier for AcceptAny {
    fn verify_client_cert<'a>(
        &self,
        _: &Cert<'a>,
        _: &[&'a [u8]],
        _: UnixTime,
    ) -> Result<(), Rejection> {
        Ok(())
    }
}

/// Path building to the client root: a chain it accepts must be the
/// script's own certificate.
pub struct ClientChain;

impl ClientCertVerifier for ClientChain {
    fn verify_client_cert<'a>(
        &self,
        end_entity: &Cert<'a>,
        intermediates: &[&'a [u8]],
        now: UnixTime,
    ) -> Result<(), Rejection> {
        Verifier::new(&CLIENT_ANCHORS[..]).verify_client_cert(end_entity, intermediates, now)?;
        let ours = Cert::parse(P256_CERT).unwrap();
        assert_eq!(
            parts(end_entity),
            parts(&ours),
            "a changed certificate chains to the client root"
        );
        Ok(())
    }
}

/// What a signature covers in a certificate, and the signature.
fn parts<'a>(c: &Cert<'a>) -> (&'a [u8], &'a [u8], &'a [u8]) {
    (c.tbs(), c.signature_algorithm(), c.signature())
}

/// A run of one server over `stream`.
struct Run {
    out: Outcome,
    scheme: Option<SignatureScheme>,
    recv: usize,
}

fn run<V: ClientCertVerifier>(
    verifier: V,
    required: bool,
    seed: u8,
    stream: &[u8],
    rng: &mut Rng,
) -> Run {
    let recv = if rng.chance(1, 4) {
        MIN_BUFFER_LEN
    } else {
        RECOMMENDED_BUFFER_LEN
    };
    let (mut r, mut s) = (vec![0; recv], vec![0; MIN_BUFFER_LEN]);
    let check = if required {
        ClientCheck::required(verifier, NOW)
    } else {
        ClientCheck::optional(verifier, NOW)
    };
    let config = server_config(Kind::P256);
    let mut c =
        Connection::with_client_check(config, check, &mut Counter(seed), CPU, &mut r, &mut s)
            .unwrap();
    let out = drive(&mut c, stream, rng);
    let scheme = c.peer_signature_scheme();
    Run { out, scheme, recv }
}

/// The script's second flight with a certificate, in one record.
pub fn whole_flight(sc: &Script) -> Vec<u8> {
    let mut sealer = Sealer::from_secret(&sc.hs_secret);
    sealer.seal(&[sc.with_cert.concat(), vec![22]].concat())
}

/// A server seeded apart from the script gets the client's records,
/// plain and protected, reordered and mutated: its keys cannot match the
/// script's, so the handshake never completes.
pub fn plain_stage(rng: &mut Rng) -> (Outcome, Demand) {
    let sc = &*SCRIPT;
    let mut app = Sealer::from_secret(&sc.app_secret);
    let pool = [
        plain_record(22, &sc.hello),
        whole_flight(sc),
        plain_record(20, &[1]),
        plain_record(21, &[1, 0]),
        plain_record(21, &[2, 40]),
        app.seal(b"ping\x17"),
    ];
    let mut records: Vec<Vec<u8>> = vec![pool[0].clone(), pool[1].clone()];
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
    let seed = rng.range(usize::from(SEED) + 1, 255) as u8;
    let required = rng.chance(1, 2);
    let run = run(AcceptAny, required, seed, &stream, rng);
    assert!(
        !run.out.handshake_done,
        "a handshake completed under keys the script cannot have"
    );
    (run.out, Demand::None)
}

/// A server past the script's `ClientHello` gets the client's second
/// flight, with or without a certificate, its messages mutated, cut into
/// records under the client's handshake key with dummy
/// `change_cipher_spec` records in between. The handshake may complete
/// only when the records through the original `Finished` arrive
/// unchanged and in order and the server takes the flight: it carries a
/// certificate, or the server does not require one. It must when, besides,
/// nothing follows and the receive buffer holds every record; a required
/// certificate missing then must fail it.
pub fn flight_stage(rng: &mut Rng) -> (Outcome, Demand) {
    let sc = &*SCRIPT;
    let required = rng.chance(1, 2);
    let with_cert = rng.chance(3, 4);
    let x509 = rng.chance(1, 4);
    let mutating = rng.chance(7, 8);
    let originals = if with_cert {
        &sc.with_cert
    } else {
        &sc.without_cert
    };
    let sealer = Sealer::from_secret(&sc.hs_secret);
    let fl = flight_of(rng, originals, sealer, mutating, Some(0));
    let mut tail = lay_out(rng, &fl.sealed, true);
    if rng.chance(1, 8) {
        mutate(rng, &mut tail, &[], 2);
    }
    let stream = [plain_record(22, &sc.hello), tail.clone()].concat();
    let run = if x509 {
        run(ClientChain, required, SEED, &stream, rng)
    } else {
        run(AcceptAny, required, SEED, &stream, rng)
    };
    let f = follow(&tail, &fl.sealed);
    let takes = with_cert || !required;
    if run.out.handshake_done {
        assert!(
            takes && fl.may_finish(&f),
            "the handshake completed over {f:?} (certificate {with_cert}, required \
             {required}): {:?}",
            run.out
        );
        let scheme = with_cert.then_some(SignatureScheme::EcdsaSecp256r1Sha256);
        assert_eq!(run.scheme, scheme);
    }
    let last = fl.finished.is_some_and(|i| f.matched == i + 1 && f.whole);
    if last && fl.must_finish(&f, run.recv) {
        if takes {
            assert!(
                run.out.handshake_done,
                "the handshake did not complete: {:?}",
                run.out
            );
            return (run.out, Demand::Finish);
        }
        assert!(
            run.out.error.is_some(),
            "a missing certificate went through: {:?}",
            run.out
        );
        return (run.out, Demand::Refuse);
    }
    (run.out, Demand::None)
}

/// The client's flight with its certificate, unmutated, then records
/// under the client's application key, moved to its next generation after
/// each `KeyUpdate`: application data, key updates, alerts, tickets and
/// random handshake messages, mutated. The application data the server
/// hands out is a prefix of what the client sent before anything that
/// ends the reading side, all of it when every record arrives as sent and
/// none leaves the outcome open.
pub fn traffic_stage(rng: &mut Rng) -> (Outcome, Demand) {
    let sc = &*SCRIPT;
    let required = rng.chance(1, 2);
    let sealer = Sealer::from_secret(&sc.hs_secret);
    let mut fl = flight_of(rng, &sc.with_cert, sealer, false, None);
    let mut tail = lay_out(rng, &fl.sealed, false);
    let mut sealed = std::mem::take(&mut fl.sealed);
    let mut data_after = vec![0; sealed.len()];
    let mut sealer = Sealer::from_secret(&sc.app_secret);
    let nst = hex(SERVER_NST_PAYLOAD);
    let mut expect = Expect::of_client();
    for _ in 0..rng.range(1, 6) {
        let record = post_handshake_record(rng, &nst);
        let bytes = sealer.seal(&record);
        if expect.record(&record) {
            sealer.update();
        }
        tail.extend_from_slice(&bytes);
        let ccs_after = false;
        sealed.push(Sealed { bytes, ccs_after });
        data_after.push(expect.data.len());
    }
    if rng.chance(1, 8) {
        mutate(rng, &mut tail, &[], 2);
    }
    let stream = [plain_record(22, &sc.hello), tail.clone()].concat();
    let run = run(AcceptAny, required, SEED, &stream, rng);

    let f = follow(&tail, &sealed);
    let may = if fl.may_finish(&f) {
        data_after[f.matched - 1]
    } else {
        0
    };
    assert!(
        expect.data[..may].starts_with(&run.out.app_data),
        "application data handed out that the client did not send: {f:?} {:?}",
        run.out
    );
    let all = f.matched == sealed.len() && f.whole;
    if all && expect.certain && fl.must_finish(&f, run.recv) {
        assert_eq!(run.out.app_data, expect.data, "{:?}", run.out);
        return (run.out, Demand::AllData);
    }
    (run.out, Demand::None)
}
