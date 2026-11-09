//! Encoded messages parse back as the same message; invalid parts are
//! refused before anything is written.

use torajs_http1::{
    BodyDecoder, BodyKind, EncodeError, Framing, Limits, Progress, RequestHead, ResponseHead,
    Version, encode_chunk, encode_last_chunk, encode_request_head, encode_response_head,
};

#[test]
fn a_chunked_response_parses_back() {
    let mut out = Vec::new();
    let headers: &[(&str, &[u8])] = &[
        ("Date", b"Thu, 06 Nov 2026 00:00:00 GMT"),
        ("X-Echo", b"caf\xe9"),
    ];
    encode_response_head(
        &mut out,
        Version::Http11,
        404,
        "Not Found",
        headers,
        Framing::Chunked,
    )
    .unwrap();
    let big = vec![b'z'; 300];
    encode_chunk(&mut out, b"");
    encode_chunk(&mut out, b"abc");
    encode_chunk(&mut out, &big);
    encode_last_chunk(&mut out);
    assert!(out.windows(9).any(|w| w == b"\r\n12c\r\nzz"));

    let Progress::Complete { consumed, value } = ResponseHead::parse(&out, &Limits::new()).unwrap()
    else {
        panic!()
    };
    assert_eq!((value.status(), value.reason()), (404, &b"Not Found"[..]));
    assert_eq!(value.headers().get("x-echo"), Some(&b"caf\xe9"[..]));
    assert_eq!(value.body_kind("GET"), BodyKind::Chunked);
    let mut body = Vec::new();
    let done = BodyDecoder::new(BodyKind::Chunked)
        .decode(&out[consumed..], &mut body)
        .unwrap();
    assert_eq!(
        done,
        Progress::Complete {
            consumed: out.len() - consumed,
            value: ()
        }
    );
    assert_eq!(body.len(), 303);
}

#[test]
fn a_request_with_a_length_parses_back() {
    let mut out = Vec::new();
    let headers: &[(&str, &[u8])] = &[("Host", b"127.0.0.1:3000"), ("Connection", b"close")];
    encode_request_head(
        &mut out,
        "PUT",
        "/x?y=1",
        Version::Http10,
        headers,
        Framing::Length(12345678901),
    )
    .unwrap();
    let Progress::Complete { consumed, value } = RequestHead::parse(&out, &Limits::new()).unwrap()
    else {
        panic!()
    };
    assert_eq!(consumed, out.len());
    assert_eq!((value.method(), value.target()), ("PUT", "/x?y=1"));
    assert_eq!(value.version(), Version::Http10);
    assert_eq!(value.body_kind(), BodyKind::Length(12345678901));
    assert!(!value.keep_alive());
}

#[test]
fn unframed_heads_carry_the_given_headers_only() {
    let mut out = Vec::new();
    let headers: &[(&str, &[u8])] = &[("Content-Length", b"0")];
    encode_response_head(
        &mut out,
        Version::Http11,
        200,
        "",
        headers,
        Framing::Unframed,
    )
    .unwrap();
    assert_eq!(out, b"HTTP/1.1 200 \r\nContent-Length: 0\r\n\r\n");
}

#[test]
fn invalid_parts_are_refused_and_nothing_is_written() {
    let mut out = Vec::new();
    let v = Version::Http11;
    let ok: &[(&str, &[u8])] = &[("A", b"b")];
    let f = Framing::Unframed;
    let cases = [
        encode_response_head(&mut out, v, 99, "x", ok, f),
        encode_response_head(&mut out, v, 1000, "x", ok, f),
        encode_response_head(&mut out, v, 200, "O\nK", ok, f),
        encode_response_head(&mut out, v, 200, "OK", &[("Bad Name", b"x")], f),
        encode_response_head(&mut out, v, 200, "OK", &[("", b"x")], f),
        encode_response_head(&mut out, v, 200, "OK", &[("A", b"x\r\nB: y")], f),
        encode_response_head(&mut out, v, 200, "OK", &[("A", b"\0")], f),
        encode_response_head(
            &mut out,
            v,
            200,
            "OK",
            &[("content-length", b"1")],
            Framing::Length(1),
        ),
        encode_request_head(
            &mut out,
            "GET",
            "/",
            v,
            &[("Transfer-Encoding", b"chunked")],
            Framing::Chunked,
        ),
        encode_request_head(&mut out, "G T", "/", v, ok, f),
        encode_request_head(&mut out, "GET", "", v, ok, f),
        encode_request_head(&mut out, "GET", "/a b", v, ok, f),
    ];
    assert_eq!(
        cases,
        [
            Err(EncodeError::InvalidStatus),
            Err(EncodeError::InvalidStatus),
            Err(EncodeError::InvalidReason),
            Err(EncodeError::InvalidHeaderName),
            Err(EncodeError::InvalidHeaderName),
            Err(EncodeError::InvalidHeaderValue),
            Err(EncodeError::InvalidHeaderValue),
            Err(EncodeError::FramingHeader),
            Err(EncodeError::FramingHeader),
            Err(EncodeError::InvalidMethod),
            Err(EncodeError::InvalidTarget),
            Err(EncodeError::InvalidTarget),
        ]
    );
    assert!(out.is_empty());
}
