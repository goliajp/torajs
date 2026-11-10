// different: a hand-written HTTP/1.1 subset over std::net, not an HTTP
// stack; one thread drives both ends in lockstep batches of c requests
// (connect and write c requests, accept and answer c, read c responses),
// where main.ts keeps c in flight on one event loop
use std::env;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};

fn find(hay: &[u8], needle: &[u8]) -> Option<usize> {
    hay.windows(needle.len()).position(|w| w == needle)
}

fn content_length(head: &[u8]) -> usize {
    let text = std::str::from_utf8(head).unwrap();
    for line in text.split("\r\n") {
        if let Some((name, value)) = line.split_once(':') {
            if name.eq_ignore_ascii_case("content-length") {
                return value.trim().parse().unwrap();
            }
        }
    }
    0
}

// reads one request (head plus Content-Length body) and returns the body
fn read_request(s: &mut TcpStream, buf: &mut Vec<u8>) -> Vec<u8> {
    buf.clear();
    let mut chunk = [0u8; 4096];
    loop {
        if let Some(end) = find(buf, b"\r\n\r\n") {
            let len = content_length(&buf[..end]);
            while buf.len() < end + 4 + len {
                let got = s.read(&mut chunk).unwrap();
                assert!(got > 0, "request cut short");
                buf.extend_from_slice(&chunk[..got]);
            }
            return buf[end + 4..end + 4 + len].to_vec();
        }
        let got = s.read(&mut chunk).unwrap();
        assert!(got > 0, "request cut short");
        buf.extend_from_slice(&chunk[..got]);
    }
}

fn serve(s: &mut TcpStream, buf: &mut Vec<u8>) {
    let body = read_request(s, buf);
    let mut out = Vec::with_capacity(128 + body.len());
    write!(
        out,
        "HTTP/1.1 200 OK\r\nContent-Type: text/plain\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        body.len()
    )
    .unwrap();
    out.extend_from_slice(&body);
    s.write_all(&out).unwrap();
}

fn main() {
    let args: Vec<String> = env::args().collect();
    let n: usize = args[1].parse().unwrap();
    let in_flight: usize = args[2].parse().unwrap();
    let prefix = &args[3];

    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let mut buf = Vec::new();
    let mut response = Vec::new();
    let mut matched = 0u64;
    let mut total = 0u64;
    let mut i = 0;
    while i < n {
        let k = in_flight.min(n - i);
        let mut clients = Vec::with_capacity(k);
        for j in 0..k {
            let body = format!("{}{}", prefix, i + j);
            let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
            let req = format!(
                "POST /echo HTTP/1.1\r\nHost: 127.0.0.1:{}\r\nConnection: close\r\nContent-Type: text/plain\r\nContent-Length: {}\r\n\r\n{}",
                port,
                body.len(),
                body
            );
            s.write_all(req.as_bytes()).unwrap();
            clients.push((s, body));
        }
        for _ in 0..k {
            let (mut s, _) = listener.accept().unwrap();
            serve(&mut s, &mut buf);
        }
        for (mut s, body) in clients {
            response.clear();
            s.read_to_end(&mut response).unwrap();
            let end = find(&response, b"\r\n\r\n").unwrap();
            let text = &response[end + 4..];
            if response.starts_with(b"HTTP/1.1 200 ") && text == body.as_bytes() {
                matched += 1;
            }
            total += text.len() as u64;
        }
        i += k;
    }
    println!("{} {}", matched, total);
}
