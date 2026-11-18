// an encrypted flight as the fuzz driver protects it (the server's of the
// trace, or a client's second flight), and what its peer may or must make
// of a stream built from it; a test crate takes
// it with `#[path = "common/plan.rs"] mod plan;` after `common`, `conn`,
// `flight`, `mutate` and `sealer`
#![allow(dead_code)]

use crate::conn::plain_record;
use crate::flight::server_messages;
use crate::mutate::{Rng, mutate};
use crate::sealer::Sealer;

include!("../data/rfc8448_s3.rs");

/// Longest `TLSInnerPlaintext`: 2^14 bytes of content and its type
/// (§5.4).
pub const MAX_INNER_LEN: usize = (1 << 14) + 1;

/// One protected record of a plan.
pub struct Sealed {
    pub bytes: Vec<u8>,
    /// Whether a dummy `change_cipher_spec` may follow: the client is
    /// still handshaking and the record ends between two whole messages
    /// (§5, §5.1).
    pub ccs_after: bool,
}

/// The records of the server's flight, before they are laid out with
/// dummy `change_cipher_spec` records in between.
pub struct Flight {
    pub sealed: Vec<Sealed>,
    /// The record ending right after the original `Finished`, when every
    /// record up to it carries the original messages in handshake records
    /// within the length limit: the one place a handshake may complete.
    pub finished: Option<usize>,
    /// The most receive buffer the records up to `finished` take: the
    /// part of a message received so far and one whole record behind it.
    pub need: usize,
}

/// `content` with its content type and random padding; now and then an
/// unusual type, or no non-zero byte at all.
pub fn inner(rng: &mut Rng, content: &[u8], content_type: u8) -> Vec<u8> {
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

/// A dummy `change_cipher_spec`, now and then mutated.
pub fn ccs(rng: &mut Rng) -> Vec<u8> {
    let mut r = plain_record(20, &[1]);
    if rng.chance(1, 8) {
        mutate(rng, &mut r, &[], 2);
    }
    r
}

/// Whether `record` is a dummy `change_cipher_spec`, which the client
/// drops while handshaking: one byte 0x01, any legacy version (§5.1).
pub fn is_dummy_ccs(record: &[u8]) -> bool {
    record.len() == 6 && record[0] == 20 && record[3..] == [0, 1, 1]
}

/// `originals` concatenated, mutated when `mutating`; with `focus`, the
/// mutation lands on that message half of the time.
fn messages(rng: &mut Rng, originals: &[Vec<u8>], mutating: bool, focus: Option<usize>) -> Vec<u8> {
    let original = originals.concat();
    let mut messages: Vec<Vec<u8>> = originals.to_vec();
    if !mutating {
        return original;
    }
    let count = messages.len();
    match rng.below(5) {
        0 => {
            messages.remove(rng.below(count));
        }
        1 => {
            let at = rng.below(count);
            messages.insert(rng.below(count + 1), messages[at].clone());
        }
        2 => messages.swap(rng.below(count), rng.below(count)),
        3 => {
            let n = rng.below(40);
            let body = rng.bytes(n);
            let mut m = vec![rng.byte(), 0, 0, body.len() as u8];
            m.extend(body);
            messages.insert(rng.below(count + 1), m);
        }
        _ => {}
    }
    let at = if let Some(i) = focus.filter(|&i| messages.len() > i)
        && rng.chance(1, 2)
    {
        i
    } else {
        rng.below(messages.len())
    };
    let donors: Vec<&[u8]> = vec![&original];
    if rng.chance(3, 4) {
        mutate(rng, &mut messages[at], &donors, 4);
    }
    let mut hs = messages.concat();
    if rng.chance(1, 6) {
        mutate(rng, &mut hs, &[], 3);
    }
    hs
}

/// The server's flight, mutated when `mutating`, cut into protected
/// records with random inner types and padding; with `cert`, the
/// mutation lands on the `Certificate` half of the time.
pub fn flight(rng: &mut Rng, mutating: bool, cert: bool) -> Flight {
    let sealer = Sealer::new(SERVER_HS_KEY, SERVER_HS_IV);
    let focus = cert.then_some(1);
    flight_of(rng, &server_messages(), sealer, mutating, focus)
}

/// The flight of `originals`, handshake messages in order, mutated when
/// `mutating`, cut into records protected by `sealer` with random inner
/// types and padding; with `focus`, the mutation lands on that message
/// half of the time.
pub fn flight_of(
    rng: &mut Rng,
    originals: &[Vec<u8>],
    mut sealer: Sealer,
    mutating: bool,
    focus: Option<usize>,
) -> Flight {
    let original = originals.concat();
    let hs = messages(rng, originals, mutating, focus);
    let mut bounds = vec![0];
    for m in originals {
        bounds.push(bounds.last().unwrap() + m.len());
    }
    let mut ok = hs.get(..original.len()) == Some(&original[..]);
    let mut out = Flight {
        sealed: Vec::new(),
        finished: None,
        need: 0,
    };
    let (mut offset, mut rest) = (0, &hs[..]);
    while !rest.is_empty() {
        let n = match rng.below(3) {
            0 => rest.len(),
            1 => rng.range(1, rest.len()),
            _ => rng.range(1, 64).min(rest.len()),
        };
        let record = inner(rng, &rest[..n], 22);
        let bytes = sealer.seal(&record);
        if out.finished.is_none() {
            ok &= record[n] == 22 && record.len() <= MAX_INNER_LEN;
            let pending = offset - bounds.iter().rfind(|&&b| b <= offset).unwrap();
            out.need = out.need.max(pending + bytes.len());
        }
        offset += n;
        let whole = bounds.contains(&offset) && offset < original.len();
        if ok && out.finished.is_none() && offset == original.len() {
            out.finished = Some(out.sealed.len());
        }
        let ccs_after = ok && out.finished.is_none() && whole;
        out.sealed.push(Sealed { bytes, ccs_after });
        rest = &rest[n..];
    }
    out
}

/// Lays out `sealed` in order with dummy `change_cipher_spec` records
/// (now and then mutated) in front and between; none after the last
/// record unless `trailing`.
pub fn lay_out(rng: &mut Rng, sealed: &[Sealed], trailing: bool) -> Vec<u8> {
    let mut stream = Vec::new();
    if rng.chance(1, 2) {
        stream.extend(ccs(rng));
    }
    for (i, s) in sealed.iter().enumerate() {
        stream.extend_from_slice(&s.bytes);
        if rng.chance(1, 10) && (trailing || i + 1 < sealed.len()) {
            stream.extend(ccs(rng));
        }
    }
    stream
}

/// How far a stream keeps to its plan.
#[derive(Debug)]
pub struct Follow {
    /// How many planned records the stream carries unchanged and in
    /// order from its start, with nothing but dummy
    /// `change_cipher_spec` records between them.
    pub matched: usize,
    /// The number of records matched when the first dummy
    /// `change_cipher_spec` came where the client must refuse it.
    pub misplaced: Option<usize>,
    /// Whether the stream holds nothing after the records matched.
    pub whole: bool,
}

/// Walks `stream` record by record against `sealed`. A changed record
/// ends the walk: its protection cannot hold, so the client takes
/// nothing from it or after it.
pub fn follow(stream: &[u8], sealed: &[Sealed]) -> Follow {
    let mut f = Follow {
        matched: 0,
        misplaced: None,
        whole: false,
    };
    let mut rest = stream;
    while let Some(head) = rest.first_chunk::<5>() {
        let len = 5 + usize::from(u16::from_be_bytes([head[3], head[4]]));
        let Some(record) = rest.get(..len) else {
            break;
        };
        if is_dummy_ccs(record) {
            let allowed = f.matched == 0 || sealed[f.matched - 1].ccs_after;
            if !allowed && f.misplaced.is_none() {
                f.misplaced = Some(f.matched);
            }
        } else if sealed.get(f.matched).is_some_and(|s| s.bytes == record) {
            f.matched += 1;
        } else {
            break;
        }
        rest = &rest[len..];
    }
    f.whole = rest.is_empty();
    f
}

impl Flight {
    /// Whether a client fed `f` may complete the handshake: the records
    /// through the original `Finished` arrive unchanged and in order,
    /// with dummy `change_cipher_spec` records only between whole
    /// messages.
    pub fn may_finish(&self, f: &Follow) -> bool {
        self.finished
            .is_some_and(|i| f.matched > i && f.misplaced.is_none_or(|m| m > i))
    }

    /// Whether it must: it may, nothing comes after a dummy
    /// `change_cipher_spec` it must refuse, and its receive buffer of
    /// `recv` bytes holds what the flight takes.
    pub fn must_finish(&self, f: &Follow, recv: usize) -> bool {
        self.may_finish(f) && f.misplaced.is_none() && self.need <= recv
    }
}
