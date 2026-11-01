//! A runner for x509-limbo test cases (https://github.com/C2SP/x509-limbo):
//! each case gives trusted roots, untrusted intermediates, a peer
//! certificate, a validation time and an expected peer name, and expects
//! the chain to be accepted or refused.

use std::collections::BTreeMap;
use std::time::{SystemTime, UNIX_EPOCH};

use torajs_x509::ext::KeyUsage;
use torajs_x509::{Cert, Error, ServerName, TrustAnchor, UnixTime, Verifier};

use crate::json::Json;

pub mod known;

pub struct Outcome {
    pub id: String,
    pub expect_success: bool,
    pub result: Result<(), String>,
}

pub fn load(path: &str) -> Json {
    let text = std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{path}: {e}"));
    Json::parse(&text)
}

fn field<'j>(case: &'j Json, key: &str) -> Option<&'j Json> {
    match case {
        Json::Obj(m) => m.get(key).filter(|v| !matches!(v, Json::Null)),
        _ => panic!("not an object"),
    }
}

// cases outside what the crate validates: client certificates, CRLs, live
// network chains and ML-DSA signatures
pub fn in_scope(case: &Json) -> bool {
    let id = case.get("id").str();
    case.get("validation_kind").str() == "SERVER"
        && !["crl::", "online::", "rfc9881::"]
            .iter()
            .any(|p| id.starts_with(p))
}

pub fn run_all(doc: &Json) -> Vec<Outcome> {
    doc.get("testcases")
        .arr()
        .iter()
        .filter(|c| in_scope(c))
        .map(|case| Outcome {
            id: case.get("id").str().to_owned(),
            expect_success: match case.get("expected_result").str() {
                "SUCCESS" => true,
                "FAILURE" => false,
                other => panic!("unknown expected_result {other}"),
            },
            result: run(case),
        })
        .collect()
}

/// The trusted roots of a case, DER-encoded.
pub fn trusted_certs(case: &Json) -> Vec<Vec<u8>> {
    pem_list(case.get("trusted_certs"))
}

/// The validation time of a case, or the current time when it names none.
pub fn validation_time(case: &Json) -> UnixTime {
    match field(case, "validation_time") {
        Some(t) => iso_time(t.str()),
        None => {
            let secs = SystemTime::now().duration_since(UNIX_EPOCH).unwrap();
            UnixTime::from_secs(secs.as_secs())
        }
    }
}

fn run(case: &Json) -> Result<(), String> {
    let debug = |e: Error| format!("{e:?}");
    let roots = trusted_certs(case);
    let inters: Vec<Vec<u8>> = pem_list(case.get("untrusted_intermediates"));
    let leaf_der = pem(case.get("peer_certificate").str());
    let now = validation_time(case);
    // trusted roots are loaded as a TLS client loads its root store: a
    // root refused there never becomes an anchor
    let anchors: Vec<TrustAnchor<'_>> = roots
        .iter()
        .filter_map(|r| TrustAnchor::from_root_cert_der(r, now).ok())
        .collect();
    let inter_refs: Vec<&[u8]> = inters.iter().map(Vec::as_slice).collect();
    let mut verifier = Verifier::new(&anchors);
    if let Some(depth) = field(case, "max_chain_depth") {
        verifier = verifier.with_max_depth(depth.num() as usize);
    }
    let leaf = Cert::parse(&leaf_der).map_err(debug)?;
    verifier
        .verify_chain(&leaf, &inter_refs, now)
        .map_err(debug)?;
    // the TLS layer's policy for a key that signs the handshake
    if strings(case.get("key_usage")).contains(&"digitalSignature")
        && let Some(ku) = leaf.key_usage()
        && !KeyUsage::from_der(ku).map_err(debug)?.digital_signature()
    {
        return Err("leaf key usage without digitalSignature".to_owned());
    }
    match field(case, "expected_peer_name") {
        Some(name) => {
            let value = name.get("value").str();
            let server_name = ServerName::try_from(value).map_err(debug)?;
            match (name.get("kind").str(), server_name) {
                ("DNS", ServerName::DnsName(_)) | ("IP", ServerName::IpAddress(_)) => {}
                (kind, _) => panic!("peer name {value:?} is not of kind {kind}"),
            }
            leaf.verify_is_valid_for_name(&server_name).map_err(debug)
        }
        None => Ok(()),
    }
}

fn strings(v: &Json) -> Vec<&str> {
    v.arr().iter().map(Json::str).collect()
}

fn pem_list(v: &Json) -> Vec<Vec<u8>> {
    v.arr().iter().map(|p| pem(p.str())).collect()
}

fn pem(text: &str) -> Vec<u8> {
    let body: String = text
        .lines()
        .filter(|l| !l.starts_with("-----"))
        .collect::<String>();
    base64(body.trim())
}

fn base64(s: &str) -> Vec<u8> {
    let val = |c: u8| -> u32 {
        match c {
            b'A'..=b'Z' => u32::from(c - b'A'),
            b'a'..=b'z' => u32::from(c - b'a') + 26,
            b'0'..=b'9' => u32::from(c - b'0') + 52,
            b'+' => 62,
            b'/' => 63,
            _ => panic!("bad base64 character {:?}", c as char),
        }
    };
    let data: Vec<u8> = s.bytes().filter(|&c| c != b'=').collect();
    let mut out = Vec::with_capacity(data.len() * 3 / 4);
    for chunk in data.chunks(4) {
        let mut acc = 0u32;
        for (i, &c) in chunk.iter().enumerate() {
            acc |= val(c) << (18 - 6 * i);
        }
        let bytes = acc.to_be_bytes();
        out.extend_from_slice(&bytes[1..chunk.len()]);
    }
    out
}

// "2024-01-01T00:00:00+00:00", always UTC in the corpus, sometimes with
// fractional seconds, which whole seconds since the epoch round down
fn iso_time(s: &str) -> UnixTime {
    assert!(s.ends_with("+00:00") && s.len() >= 25, "time {s:?}");
    let digits: String = s[..19].chars().filter(char::is_ascii_digit).collect();
    UnixTime::from_generalized_time(format!("{digits}Z").as_bytes()).unwrap()
}

/// Compares outcomes with the expected results and the known deviations,
/// printing a table of expected × actual, the refusal reasons, every known
/// deviation and every unexpected outcome. Returns how many outcomes were
/// unexpected: a deviation not on the list, or a listed case that now
/// matches its expectation.
pub fn report(outcomes: &[Outcome], deviations: &BTreeMap<&str, &str>) -> usize {
    let mut table = [[0usize; 2]; 2];
    let mut reasons: BTreeMap<&str, [usize; 2]> = BTreeMap::new();
    let mut unexpected = 0;
    let mut deviated = 0;
    for o in outcomes {
        let accepted = o.result.is_ok();
        table[usize::from(o.expect_success)][usize::from(accepted)] += 1;
        if let Err(e) = &o.result {
            reasons.entry(e.as_str()).or_default()[usize::from(o.expect_success)] += 1;
        }
        let deviates = accepted != o.expect_success;
        match (deviates, deviations.get(o.id.as_str())) {
            (false, None) => {}
            (true, Some(why)) => {
                deviated += 1;
                std::println!(
                    "KNOWN {} expected {} got {:?}: {why}",
                    o.id,
                    ok(o),
                    o.result
                );
            }
            (true, None) => {
                unexpected += 1;
                std::println!("UNEXPECTED {} expected {} got {:?}", o.id, ok(o), o.result);
            }
            (false, Some(_)) => {
                unexpected += 1;
                std::println!("NOW PASSES {} (remove from the known list)", o.id);
            }
        }
    }
    for (reason, [failure, success]) in &reasons {
        std::println!(
            "refused with {reason}: expected FAILURE {failure}, expected SUCCESS {success}"
        );
    }
    std::println!(
        "cases {}: expected SUCCESS accepted {} refused {}; expected FAILURE accepted {} refused {}; known deviations {deviated}; unexpected {unexpected}",
        outcomes.len(),
        table[1][1],
        table[1][0],
        table[0][1],
        table[0][0],
    );
    unexpected
}

/// The listed deviations that no outcome carries, which a renamed or
/// removed case would leave behind.
pub fn unseen<'d>(outcomes: &[Outcome], deviations: &BTreeMap<&'d str, &str>) -> Vec<&'d str> {
    deviations
        .keys()
        .copied()
        .filter(|id| !outcomes.iter().any(|o| o.id == *id))
        .collect()
}

fn ok(o: &Outcome) -> &'static str {
    if o.expect_success {
        "SUCCESS"
    } else {
        "FAILURE"
    }
}
