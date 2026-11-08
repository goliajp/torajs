//! The examples of RFC 9110 / 9112 and every error branch.

use torajs_http1::{
    BodyDecoder, BodyKind, Error, Limits, Progress, RequestHead, ResponseHead, Version,
};

fn request(buf: &[u8]) -> Result<(usize, RequestHead), Error> {
    match RequestHead::parse(buf, &Limits::new())? {
        Progress::Complete { consumed, value } => Ok((consumed, value)),
        Progress::Incomplete => panic!("incomplete: {:?}", String::from_utf8_lossy(buf)),
    }
}

fn response(buf: &[u8]) -> Result<(usize, ResponseHead), Error> {
    match ResponseHead::parse(buf, &Limits::new())? {
        Progress::Complete { consumed, value } => Ok((consumed, value)),
        Progress::Incomplete => panic!("incomplete"),
    }
}

fn body(kind: BodyKind, input: &[u8]) -> Result<(usize, Vec<u8>), Error> {
    let mut out = Vec::new();
    match BodyDecoder::new(kind).decode(input, &mut out)? {
        Progress::Complete { consumed, .. } => Ok((consumed, out)),
        Progress::Incomplete => panic!("body incomplete"),
    }
}

#[test]
fn rfc9110_example_exchange() {
    let req = b"GET /hello.txt HTTP/1.1\r\nUser-Agent: curl/7.64.1\r\nHost: www.example.com\r\nAccept-Language: en, mi\r\n\r\n";
    let (n, head) = request(req).unwrap();
    assert_eq!(n, req.len());
    assert_eq!((head.method(), head.target()), ("GET", "/hello.txt"));
    assert_eq!(head.version(), Version::Http11);
    let names: Vec<&str> = head.headers().iter().map(|h| h.name()).collect();
    assert_eq!(names, ["User-Agent", "Host", "Accept-Language"]);
    assert_eq!(head.headers().get("ACCEPT-language"), Some(&b"en, mi"[..]));
    assert!(head.keep_alive());

    let res = b"HTTP/1.1 200 OK\r\nDate: Mon, 27 Jul 2009 12:28:53 GMT\r\nServer: Apache\r\nLast-Modified: Wed, 22 Jul 2009 19:15:56 GMT\r\nETag: \"34aa387-d-1568eb00\"\r\nAccept-Ranges: bytes\r\nContent-Length: 51\r\nVary: Accept-Encoding\r\nContent-Type: text/plain\r\n\r\nHello World! My content includes a trailing CRLF.\r\n";
    let (n, head) = response(res).unwrap();
    assert_eq!((head.status(), head.reason()), (200, &b"OK"[..]));
    assert_eq!(head.body_kind("GET"), BodyKind::Length(51));
    let (m, content) = body(head.body_kind("GET"), &res[n..]).unwrap();
    assert_eq!(n + m, res.len());
    assert_eq!(
        content,
        b"Hello World! My content includes a trailing CRLF.\r\n"
    );
}

#[test]
fn rfc9112_request_target_forms() {
    for (line, target) in [
        ("GET /where?q=now HTTP/1.1", "/where?q=now"),
        (
            "GET http://www.example.org/pub/WWW/TheProject.html HTTP/1.1",
            "http://www.example.org/pub/WWW/TheProject.html",
        ),
        ("CONNECT www.example.com:80 HTTP/1.1", "www.example.com:80"),
        ("OPTIONS * HTTP/1.1", "*"),
    ] {
        let msg = format!("{line}\r\nHost: www.example.org\r\n\r\n");
        assert_eq!(request(msg.as_bytes()).unwrap().1.target(), target);
    }
}

#[test]
fn rfc9112_chunked_body_with_extension_and_trailer() {
    let req = b"POST /up HTTP/1.1\r\nHost: a\r\nTransfer-Encoding: gzip, chunked\r\n\r\n";
    let (_, head) = request(req).unwrap();
    assert_eq!(head.body_kind(), BodyKind::Chunked);
    let chunks = b"1a; ignore=\"stuff\"\r\nabcdefghijklmnopqrstuvwxyz\r\n10 ;x\r\n1234567890abcdef\r\n0\r\nsome-trailer: x\r\nanother: y\r\n\r\nnext";
    let (n, content) = body(BodyKind::Chunked, chunks).unwrap();
    assert_eq!(&chunks[n..], b"next");
    assert_eq!(content, b"abcdefghijklmnopqrstuvwxyz1234567890abcdef");
}

#[test]
fn keep_alive_follows_version_and_connection() {
    let cases: [(&[u8], bool); 6] = [
        (b"GET / HTTP/1.1\r\n\r\n", true),
        (b"GET / HTTP/1.1\r\nConnection: Close\r\n\r\n", false),
        (
            b"GET / HTTP/1.1\r\nConnection: upgrade, close\r\n\r\n",
            false,
        ),
        (b"GET / HTTP/1.0\r\n\r\n", false),
        (b"GET / HTTP/1.0\r\nConnection: Keep-Alive\r\n\r\n", true),
        (
            b"POST / HTTP/1.0\r\nConnection: keep-alive\r\nTransfer-Encoding: chunked\r\n\r\n",
            false,
        ),
    ];
    for (msg, keep) in cases {
        assert_eq!(request(msg).unwrap().1.keep_alive(), keep, "{msg:?}");
    }
    let (_, res) = response(b"HTTP/1.0 200 OK\r\nConnection: keep-alive\r\n\r\n").unwrap();
    assert!(res.keep_alive());
    assert_eq!(res.body_kind("GET"), BodyKind::UntilClose);
}

#[test]
fn response_bodies_by_status_and_method() {
    let (_, h) = response(b"HTTP/1.1 204 No Content\r\nContent-Length: 9\r\n\r\n").unwrap();
    assert_eq!(h.body_kind("GET"), BodyKind::Length(0));
    let (_, h) = response(b"HTTP/1.1 200 OK\r\nContent-Length: 9\r\n\r\n").unwrap();
    assert_eq!(h.body_kind("HEAD"), BodyKind::Length(0));
    assert_eq!(h.body_kind("CONNECT"), BodyKind::Length(0));
    let (_, h) = response(b"HTTP/1.1 304 Not Modified\r\n\r\n").unwrap();
    assert_eq!(h.body_kind("GET"), BodyKind::Length(0));
    let (_, h) = response(b"HTTP/1.1 200 OK\r\nTransfer-Encoding: gzip\r\n\r\n").unwrap();
    assert_eq!(h.body_kind("GET"), BodyKind::UntilClose);
    let (_, h) = response(b"HTTP/1.1 404\r\n\r\n").unwrap();
    assert_eq!((h.status(), h.reason()), (404, &b""[..]));
}

#[test]
fn values_lose_surrounding_whitespace_and_keep_obs_text() {
    let (_, h) =
        request(b"GET / HTTP/1.1\r\nX-A: \t  spaced out \t\r\nX-B:\xe9t\xe9\r\nX-C:\r\n\r\n")
            .unwrap();
    assert_eq!(h.headers().get("x-a"), Some(&b"spaced out"[..]));
    assert_eq!(h.headers().get("x-b"), Some(&b"\xe9t\xe9"[..]));
    assert_eq!(h.headers().get("x-c"), Some(&b""[..]));
}

#[test]
fn leading_empty_lines_before_a_request_are_skipped() {
    let msg = b"\r\n\r\nGET / HTTP/1.1\r\n\r\n";
    assert_eq!(request(msg).unwrap().0, msg.len());
}

#[test]
fn repeated_equal_content_lengths_are_one() {
    let msg = b"POST / HTTP/1.1\r\nContent-Length: 3, 3\r\nContent-Length: 3\r\n\r\n";
    assert_eq!(request(msg).unwrap().1.body_kind(), BodyKind::Length(3));
}

#[test]
fn head_errors() {
    let cases: &[(&[u8], Error)] = &[
        (b"GET / HTTP/1.1\n\n", Error::InvalidLineEnding),
        (
            b"GET / HTTP/1.1\r\nA: b\rc\r\n\r\n",
            Error::InvalidLineEnding,
        ),
        (b"GET /\r\n\r\n", Error::InvalidRequestLine),
        (b"GET  / HTTP/1.1\r\n\r\n", Error::InvalidTarget),
        (b"G(T / HTTP/1.1\r\n\r\n", Error::InvalidMethod),
        (b"GET /\x7f HTTP/1.1\r\n\r\n", Error::InvalidTarget),
        (b"GET / HTTP/1.1 \r\n\r\n", Error::InvalidVersion),
        (b"GET / HTTP/2.0\r\n\r\n", Error::UnsupportedVersion),
        (b"GET / http/1.1\r\n\r\n", Error::InvalidVersion),
        (
            b"GET / HTTP/1.1\r\nHost : a\r\n\r\n",
            Error::InvalidHeaderName,
        ),
        (b"GET / HTTP/1.1\r\n: a\r\n\r\n", Error::InvalidHeaderName),
        (
            b"GET / HTTP/1.1\r\nno colon\r\n\r\n",
            Error::InvalidHeaderName,
        ),
        (
            b"GET / HTTP/1.1\r\nA: b\0c\r\n\r\n",
            Error::InvalidHeaderValue,
        ),
        (
            b"GET / HTTP/1.1\r\nA: b\r\n c\r\n\r\n",
            Error::ObsoleteLineFolding,
        ),
        (
            b"GET / HTTP/1.1\r\n\tA: b\r\n\r\n",
            Error::ObsoleteLineFolding,
        ),
        (
            b"POST / HTTP/1.1\r\nContent-Length: 3, 4\r\n\r\n",
            Error::InvalidContentLength,
        ),
        (
            b"POST / HTTP/1.1\r\nContent-Length: 3\r\nContent-Length: 4\r\n\r\n",
            Error::InvalidContentLength,
        ),
        (
            b"POST / HTTP/1.1\r\nContent-Length: -1\r\n\r\n",
            Error::InvalidContentLength,
        ),
        (
            b"POST / HTTP/1.1\r\nContent-Length:\r\n\r\n",
            Error::InvalidContentLength,
        ),
        (
            b"POST / HTTP/1.1\r\nContent-Length: 99999999999999999999\r\n\r\n",
            Error::InvalidContentLength,
        ),
        (
            b"POST / HTTP/1.1\r\nContent-Length: 3\r\nTransfer-Encoding: chunked\r\n\r\n",
            Error::ContentLengthWithTransferEncoding,
        ),
        (
            b"POST / HTTP/1.1\r\nTransfer-Encoding: gzip\r\n\r\n",
            Error::UnsupportedTransferCoding,
        ),
        (
            b"POST / HTTP/1.1\r\nTransfer-Encoding: chunked, chunked\r\n\r\n",
            Error::UnsupportedTransferCoding,
        ),
    ];
    for &(msg, want) in cases {
        assert_eq!(
            RequestHead::parse(msg, &Limits::new()),
            Err(want),
            "{msg:?}"
        );
    }
    let statuses: &[(&[u8], Error)] = &[
        (b"HTTP/1.1 20 OK\r\n\r\n", Error::InvalidStatusLine),
        (b"HTTP/1.1 2000 OK\r\n\r\n", Error::InvalidStatusLine),
        (b"HTTP/1.1 099 x\r\n\r\n", Error::InvalidStatusLine),
        (b"HTTP/1.1  200 OK\r\n\r\n", Error::InvalidStatusLine),
        (b"HTTP/1.1 200 O\x01K\r\n\r\n", Error::InvalidStatusLine),
        (b"HTTP/1\r\n\r\n", Error::InvalidStatusLine),
        (b"HTTP/3.0 200 OK\r\n\r\n", Error::UnsupportedVersion),
        (b"\r\nHTTP/1.1 200 OK\r\n\r\n", Error::InvalidStatusLine),
    ];
    for &(msg, want) in statuses {
        assert_eq!(
            ResponseHead::parse(msg, &Limits::new()),
            Err(want),
            "{msg:?}"
        );
    }
}

#[test]
fn the_head_limit_holds_whether_or_not_the_head_has_ended() {
    let limits = Limits::new().max_head_len(32);
    let ok = b"GET / HTTP/1.1\r\nA: 012345678\r\n\r\n";
    assert_eq!(ok.len(), 32);
    assert!(matches!(
        RequestHead::parse(ok, &limits),
        Ok(Progress::Complete { .. })
    ));
    let long = b"GET / HTTP/1.1\r\nA: 01234567890\r\n\r\n";
    assert_eq!(RequestHead::parse(long, &limits), Err(Error::HeadTooLarge));
    assert_eq!(
        RequestHead::parse(&long[..33], &limits),
        Err(Error::HeadTooLarge)
    );
    assert_eq!(
        RequestHead::parse(&long[..32], &limits),
        Ok(Progress::Incomplete)
    );
}

#[test]
fn body_errors() {
    let cases: &[(&[u8], Error)] = &[
        (b"\r\n", Error::InvalidChunkSize),
        (b"g\r\n", Error::InvalidChunkSize),
        (b" 1\r\n", Error::InvalidChunkSize),
        (b"1 x\r\n", Error::InvalidChunkSize),
        (b"10000000000000000\r\n", Error::InvalidChunkSize),
        (b"1\na", Error::InvalidChunkSize),
        (b"1\r\nab\r\n", Error::InvalidChunk),
        (b"1;e\n", Error::InvalidChunk),
        (b"0\r\nx: y\n\r\n", Error::InvalidChunk),
        (b"0\r\n\n", Error::InvalidChunk),
        (b"0\r\n\r\r", Error::InvalidChunk),
    ];
    for &(input, want) in cases {
        let mut d = BodyDecoder::new(BodyKind::Chunked);
        let mut out = Vec::new();
        assert_eq!(d.decode(input, &mut out), Err(want), "{input:?}");
        assert_eq!(d.decode(b"0\r\n\r\n", &mut out), Err(want));
        assert_eq!(d.finish(), Err(want));
    }
    let mut d = BodyDecoder::new(BodyKind::Length(4));
    let mut out = Vec::new();
    assert_eq!(d.decode(b"ab", &mut out), Ok(Progress::Incomplete));
    assert_eq!(d.finish(), Err(Error::BodyTruncated));
    let mut d = BodyDecoder::new(BodyKind::UntilClose);
    assert_eq!(d.decode(b"ab", &mut out), Ok(Progress::Incomplete));
    assert_eq!(d.finish(), Ok(()));
    assert_eq!(out, b"abab");
}
