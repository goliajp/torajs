//! The same bytes cut into pieces at random give the same messages, the
//! same bodies and the same first error as when given all at once.

use torajs_http1::{BodyDecoder, Error, Limits, Progress, RequestHead, ResponseHead};

#[derive(Debug, PartialEq)]
enum Event {
    Request(RequestHead, Vec<u8>),
    Response(ResponseHead, Vec<u8>),
    Failed(Error),
    /// The input ended: bytes left over and how the open body ended.
    End(usize, Option<Result<(), Error>>),
}

enum Open {
    Request(RequestHead),
    Response(ResponseHead),
}

/// Read pipelined messages from `segments` as a connection would.
fn read_all(segments: &[&[u8]], responses: bool, limits: &Limits) -> Vec<Event> {
    let mut buf: Vec<u8> = Vec::new();
    let mut events = Vec::new();
    let mut open: Option<(Open, BodyDecoder, Vec<u8>)> = None;
    for seg in segments {
        buf.extend_from_slice(seg);
        loop {
            let Some((head, mut decoder, mut out)) = open.take() else {
                if buf.is_empty() {
                    break;
                }
                let parsed = if responses {
                    ResponseHead::parse(&buf, limits).map(|p| match p {
                        Progress::Incomplete => None,
                        Progress::Complete { consumed, value } => {
                            let kind = value.body_kind("GET");
                            Some((consumed, Open::Response(value), kind))
                        }
                    })
                } else {
                    RequestHead::parse(&buf, limits).map(|p| match p {
                        Progress::Incomplete => None,
                        Progress::Complete { consumed, value } => {
                            let kind = value.body_kind();
                            Some((consumed, Open::Request(value), kind))
                        }
                    })
                };
                match parsed {
                    Err(e) => {
                        events.push(Event::Failed(e));
                        return events;
                    }
                    Ok(None) => break,
                    Ok(Some((consumed, head, kind))) => {
                        buf.drain(..consumed);
                        open = Some((head, BodyDecoder::with_limits(kind, limits), Vec::new()));
                    }
                }
                continue;
            };
            match decoder.decode(&buf, &mut out) {
                Err(e) => {
                    events.push(Event::Failed(e));
                    return events;
                }
                Ok(Progress::Incomplete) => {
                    buf.clear();
                    open = Some((head, decoder, out));
                    break;
                }
                Ok(Progress::Complete { consumed, .. }) => {
                    buf.drain(..consumed);
                    events.push(match head {
                        Open::Request(h) => Event::Request(h, out),
                        Open::Response(h) => Event::Response(h, out),
                    });
                }
            }
        }
    }
    events.push(Event::End(buf.len(), open.map(|(_, d, _)| d.finish())));
    events
}

/// xorshift64*: a fixed sequence for each seed.
struct Rng(u64);

impl Rng {
    fn below(&mut self, n: usize) -> usize {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        (self.0.wrapping_mul(0x2545_f491_4f6c_dd1d) >> 33) as usize % n
    }
}

fn cut<'a>(input: &'a [u8], rng: &mut Rng) -> Vec<&'a [u8]> {
    let pieces = 1 + rng.below(input.len().min(40));
    let mut cuts: Vec<usize> = (0..pieces).map(|_| rng.below(input.len() + 1)).collect();
    cuts.push(0);
    cuts.push(input.len());
    cuts.sort_unstable();
    cuts.windows(2).map(|w| &input[w[0]..w[1]]).collect()
}

fn check(input: &[u8], responses: bool, limits: &Limits) {
    let whole = read_all(&[input], responses, limits);
    let bytes: Vec<&[u8]> = input.chunks(1).collect();
    assert_eq!(read_all(&bytes, responses, limits), whole, "byte at a time");
    for seed in 1..=300u64 {
        let mut rng = Rng(seed.wrapping_mul(0x9e37_79b9_7f4a_7c15));
        let segments = cut(input, &mut rng);
        assert_eq!(
            read_all(&segments, responses, limits),
            whole,
            "seed {seed}: {segments:?}"
        );
    }
}

const PIPELINED: &[u8] = b"\r\nGET /a HTTP/1.1\r\nHost: x\r\n\r\n\
POST /b?q=1 HTTP/1.1\r\nHost: x\r\nContent-Length: 11\r\n\r\nhello world\
POST /c HTTP/1.1\r\nTransfer-Encoding: chunked\r\n\r\n5;a=b\r\nhello\r\n1 \r\n \r\n5\r\nworld\r\n0\r\nT: v\r\n\r\n\
GET /d HTTP/1.0\r\nConnection: keep-alive\r\nX-Long:   padded value  \r\n\r\nGET /e HT";

#[test]
fn pipelined_requests_read_the_same_however_cut() {
    let whole = read_all(&[PIPELINED], false, &Limits::new());
    assert_eq!(whole.len(), 5);
    let Event::Request(h, body) = &whole[2] else {
        panic!("{whole:?}")
    };
    assert_eq!((h.target(), body.as_slice()), ("/c", &b"hello world"[..]));
    assert_eq!(whole[4], Event::End(9, None));
    check(PIPELINED, false, &Limits::new());
}

#[test]
fn responses_read_the_same_however_cut() {
    let input = b"HTTP/1.1 200 OK\r\nContent-Length: 3\r\n\r\nabc\
HTTP/1.1 100 Continue\r\n\r\n\
HTTP/1.1 201 Created\r\nTransfer-Encoding: chunked\r\n\r\n3\r\nxyz\r\n0\r\n\r\n\
HTTP/1.0 200 OK\r\n\r\nthe rest until close";
    let whole = read_all(&[input], true, &Limits::new());
    assert_eq!(whole.len(), 4);
    assert_eq!(whole[3], Event::End(0, Some(Ok(()))));
    check(input, true, &Limits::new());
}

#[test]
fn errors_are_the_same_however_cut() {
    let bad: &[&[u8]] = &[
        b"GET / HTTP/1.1\r\nHost: x\r\n\r\nGET / HTTP/1.1\r\nA: b\r\n folded\r\n\r\n",
        b"POST / HTTP/1.1\r\nContent-Length: 2\r\nContent-Length: 3\r\n\r\nab",
        b"POST / HTTP/1.1\r\nTransfer-Encoding: chunked\r\n\r\n3\r\nabcd\r\n",
        b"POST / HTTP/1.1\r\nTransfer-Encoding: chunked\r\n\r\nfffffffffffffffff\r\n",
        b"POST / HTTP/1.1\r\nContent-Length: 4\r\n\r\nab",
        b"GET / HTTP/1.1\r\nX: 012345678901234567890123456789012345678901234567890123456789\r\n\r\n",
        b"POST / HTTP/1.1\r\nTransfer-Encoding: chunked\r\n\r\n1;abcdefgh\r\nx\r\n0\r\n\r\n",
        b"POST / HTTP/1.1\r\nTransfer-Encoding: chunked\r\n\r\n0\r\nT: 0123456789a\r\n\r\n",
    ];
    let limits = Limits::new()
        .max_head_len(64)
        .max_chunk_ext_len(8)
        .max_trailer_len(15);
    for input in bad {
        let whole = read_all(&[input], false, &limits);
        assert!(
            matches!(
                whole.last(),
                Some(Event::Failed(_) | Event::End(_, Some(Err(_))))
            ),
            "{whole:?}"
        );
        check(input, false, &limits);
    }
}
