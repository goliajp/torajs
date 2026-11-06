//! The bounds on what a chunked body reads past, the version and
//! keep-alive rules of RFC 9110 §2.5 and RFC 9112 §6.1, and `Host`.

use torajs_http1::{
    BodyDecoder, BodyKind, Error, Limits, Progress, RequestHead, ResponseHead, Version,
};

/// Decode `input` under `limits`, whole and then one byte at a time;
/// both must give the same answer, which is returned.
fn chunked(input: &[u8], limits: &Limits) -> Result<Vec<u8>, Error> {
    let whole = {
        let mut d = BodyDecoder::with_limits(BodyKind::Chunked, limits);
        let mut out = Vec::new();
        d.decode(input, &mut out).map(|p| (p, out))
    };
    let mut d = BodyDecoder::with_limits(BodyKind::Chunked, limits);
    let mut out = Vec::new();
    let mut bytewise = Ok(Progress::Incomplete);
    for (i, b) in input.iter().enumerate() {
        bytewise = d.decode(core::slice::from_ref(b), &mut out);
        match bytewise {
            Err(_) => break,
            Ok(Progress::Complete { .. }) => {
                bytewise = Ok(Progress::Complete {
                    consumed: i + 1,
                    value: (),
                });
                break;
            }
            Ok(Progress::Incomplete) => {}
        }
    }
    let bytewise = bytewise.map(|p| (p, out));
    assert_eq!(whole, bytewise, "{input:?}");
    match whole? {
        (Progress::Complete { consumed, .. }, out) if consumed == input.len() => Ok(out),
        other => panic!("{other:?}"),
    }
}

#[test]
fn chunk_extensions_are_bounded_per_chunk() {
    let limits = Limits::new().max_chunk_ext_len(8);
    // `;a=bcdef` is 8 bytes, the CR after it not counted
    let at = b"1;a=bcdef\r\nx\r\n2;a=bcdef\r\nyz\r\n0;a=bcdef\r\n\r\n";
    assert_eq!(chunked(at, &limits), Ok(b"xyz".to_vec()));
    let over = b"1;a=bcdefg\r\nx\r\n0\r\n\r\n";
    assert_eq!(chunked(over, &limits), Err(Error::ChunkExtensionTooLarge));
    let last = b"1\r\nx\r\n0;a=bcdefg\r\n\r\n";
    assert_eq!(chunked(last, &limits), Err(Error::ChunkExtensionTooLarge));
    // whitespace before the `;` belongs to the size line, not the extension
    let ws = b"1 \t ;a=bcdef\r\nx\r\n0\r\n\r\n";
    assert_eq!(chunked(ws, &limits), Ok(b"x".to_vec()));
}

#[test]
fn an_unterminated_extension_fails_once_past_the_bound() {
    let limits = Limits::new().max_chunk_ext_len(4);
    let mut d = BodyDecoder::with_limits(BodyKind::Chunked, &limits);
    let mut out = Vec::new();
    assert_eq!(d.decode(b"1;abc", &mut out), Ok(Progress::Incomplete));
    assert_eq!(d.decode(b"d", &mut out), Err(Error::ChunkExtensionTooLarge));
    assert_eq!(
        d.decode(b"\r\n", &mut out),
        Err(Error::ChunkExtensionTooLarge)
    );
    assert_eq!(d.finish(), Err(Error::ChunkExtensionTooLarge));
}

#[test]
fn the_default_extension_bound_is_16_kib() {
    let mut body = b"1;".to_vec();
    body.resize(16 * 1024 + 1, b'e');
    body.extend_from_slice(b"\r\nx\r\n0\r\n\r\n");
    assert_eq!(chunked(&body, &Limits::new()), Ok(b"x".to_vec()));
    let mut over = b"1;".to_vec();
    over.resize(16 * 1024 + 2, b'e');
    over.extend_from_slice(b"\r\nx\r\n0\r\n\r\n");
    assert_eq!(
        chunked(&over, &Limits::new()),
        Err(Error::ChunkExtensionTooLarge)
    );
    let mut endless = BodyDecoder::new(BodyKind::Chunked);
    let mut out = Vec::new();
    assert_eq!(endless.decode(b"1;", &mut out), Ok(Progress::Incomplete));
    let block = [b'e'; 1024];
    let mut result = Ok(Progress::Incomplete);
    for _ in 0..17 {
        result = endless.decode(&block, &mut out);
        if result.is_err() {
            break;
        }
    }
    assert_eq!(result, Err(Error::ChunkExtensionTooLarge));
}

#[test]
fn the_trailer_section_is_bounded_as_a_whole() {
    let limits = Limits::new().max_trailer_len(18);
    // two lines of 9 bytes each, CRLFs included; the final CRLF not counted
    let at = b"1\r\nx\r\n0\r\nA: 1234\r\nB: 5678\r\n\r\n";
    assert_eq!(chunked(at, &limits), Ok(b"x".to_vec()));
    let over = b"1\r\nx\r\n0\r\nA: 1234\r\nB: 56789\r\n\r\n";
    assert_eq!(chunked(over, &limits), Err(Error::TrailersTooLarge));
    let one = b"0\r\nA: 0123456789abcd\r\n\r\n";
    assert_eq!(chunked(one, &limits), Err(Error::TrailersTooLarge));
    let none = b"0\r\n\r\n";
    assert_eq!(chunked(none, &Limits::new().max_trailer_len(0)), Ok(vec![]));
}

#[test]
fn a_higher_minor_version_reads_as_1_1() {
    let limits = Limits::new();
    for v in ["HTTP/1.2", "HTTP/1.9"] {
        let req = format!("GET / {v}\r\nHost: a\r\n\r\n");
        let Ok(Progress::Complete { value, .. }) = RequestHead::parse(req.as_bytes(), &limits)
        else {
            panic!("{req}")
        };
        assert_eq!(value.version(), Version::Http11);
        assert!(value.keep_alive());
        let res = format!("{v} 200 OK\r\nContent-Length: 0\r\n\r\n");
        let Ok(Progress::Complete { value, .. }) = ResponseHead::parse(res.as_bytes(), &limits)
        else {
            panic!("{res}")
        };
        assert_eq!(value.version(), Version::Http11);
    }
    for v in ["HTTP/0.9", "HTTP/2.0", "HTTP/2.1"] {
        let req = format!("GET / {v}\r\n\r\n");
        assert_eq!(
            RequestHead::parse(req.as_bytes(), &limits),
            Err(Error::UnsupportedVersion),
            "{req}"
        );
    }
}

#[test]
fn an_http_1_0_response_with_transfer_encoding_closes() {
    let cases: [(&[u8], bool); 4] = [
        (
            b"HTTP/1.0 200 OK\r\nConnection: keep-alive\r\nTransfer-Encoding: chunked\r\n\r\n",
            false,
        ),
        (
            b"HTTP/1.0 200 OK\r\nConnection: keep-alive\r\nTransfer-Encoding: gzip\r\n\r\n",
            false,
        ),
        (
            b"HTTP/1.0 200 OK\r\nConnection: keep-alive\r\nContent-Length: 0\r\n\r\n",
            true,
        ),
        (
            b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n",
            true,
        ),
    ];
    for (msg, keep) in cases {
        let Ok(Progress::Complete { value, .. }) = ResponseHead::parse(msg, &Limits::new()) else {
            panic!("{msg:?}")
        };
        assert_eq!(value.keep_alive(), keep, "{msg:?}");
    }
}

#[test]
fn chunked_with_parameters_is_rejected() {
    let requests: [&[u8]; 3] = [
        b"POST / HTTP/1.1\r\nTransfer-Encoding: chunked;x\r\n\r\n",
        b"POST / HTTP/1.1\r\nTransfer-Encoding: gzip, chunked ; q=1\r\n\r\n",
        b"POST / HTTP/1.1\r\nTransfer-Encoding: chunked;\r\n\r\n",
    ];
    for msg in requests {
        assert_eq!(
            RequestHead::parse(msg, &Limits::new()),
            Err(Error::UnsupportedTransferCoding),
            "{msg:?}"
        );
    }
    let res = b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked;x\r\n\r\n";
    assert_eq!(
        ResponseHead::parse(res, &Limits::new()),
        Err(Error::UnsupportedTransferCoding)
    );
    // parameters on another coding are that coding's
    let ok = b"POST / HTTP/1.1\r\nTransfer-Encoding: gzip;level=1, chunked\r\n\r\n";
    let Ok(Progress::Complete { value, .. }) = RequestHead::parse(ok, &Limits::new()) else {
        panic!()
    };
    assert_eq!(value.body_kind(), BodyKind::Chunked);
}

#[test]
fn host_is_answered_only_when_there_is_one() {
    let cases: [(&[u8], Option<&[u8]>); 4] = [
        (b"GET / HTTP/1.1\r\n\r\n", None),
        (b"GET / HTTP/1.1\r\nhost: a:80\r\n\r\n", Some(&b"a:80"[..])),
        (
            b"GET / HTTP/1.1\r\nHost: a\r\nX: y\r\nHOST: a\r\n\r\n",
            None,
        ),
        (b"GET / HTTP/1.0\r\nHost:\r\n\r\n", Some(&b""[..])),
    ];
    for (msg, want) in cases {
        let Ok(Progress::Complete { value, .. }) = RequestHead::parse(msg, &Limits::new()) else {
            panic!("{msg:?}")
        };
        assert_eq!(value.host(), want, "{msg:?}");
    }
}
