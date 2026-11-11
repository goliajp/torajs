// different: a hand-written HTTP/1.1 subset over std::net, not an HTTP
// stack; one thread drives both ends in lockstep batches of c requests
// (connect and write c requests, accept and answer c, read c responses),
// where main.ts keeps c in flight on one event loop. The serializer is
// fixed to the record's keys; the parser is a general JSON value parser
use std::collections::HashMap;
use std::env;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};

// the record's tags and flag are parsed but never read
#[allow(dead_code)]
enum Json {
    Null,
    Bool(bool),
    Num(f64),
    Str(String),
    Arr(Vec<Json>),
    Obj(HashMap<String, Json>),
}

struct Parser<'a> {
    s: &'a [u8],
    at: usize,
}

impl Parser<'_> {
    fn ws(&mut self) {
        while self.at < self.s.len() && matches!(self.s[self.at], b' ' | b'\t' | b'\n' | b'\r') {
            self.at += 1;
        }
    }

    fn value(&mut self) -> Json {
        self.ws();
        match self.s[self.at] {
            b'{' => {
                self.at += 1;
                let mut m = HashMap::new();
                self.ws();
                if self.s[self.at] == b'}' {
                    self.at += 1;
                    return Json::Obj(m);
                }
                loop {
                    self.ws();
                    let k = self.string();
                    self.ws();
                    assert_eq!(self.s[self.at], b':');
                    self.at += 1;
                    let v = self.value();
                    m.insert(k, v);
                    self.ws();
                    self.at += 1;
                    if self.s[self.at - 1] == b'}' {
                        return Json::Obj(m);
                    }
                }
            }
            b'[' => {
                self.at += 1;
                let mut a = Vec::new();
                self.ws();
                if self.s[self.at] == b']' {
                    self.at += 1;
                    return Json::Arr(a);
                }
                loop {
                    a.push(self.value());
                    self.ws();
                    self.at += 1;
                    if self.s[self.at - 1] == b']' {
                        return Json::Arr(a);
                    }
                }
            }
            b'"' => Json::Str(self.string()),
            b't' => {
                self.at += 4;
                Json::Bool(true)
            }
            b'f' => {
                self.at += 5;
                Json::Bool(false)
            }
            b'n' => {
                self.at += 4;
                Json::Null
            }
            _ => {
                let start = self.at;
                while self.at < self.s.len()
                    && matches!(
                        self.s[self.at],
                        b'-' | b'+' | b'.' | b'e' | b'E' | b'0'..=b'9'
                    )
                {
                    self.at += 1;
                }
                let text = std::str::from_utf8(&self.s[start..self.at]).unwrap();
                Json::Num(text.parse().unwrap())
            }
        }
    }

    fn string(&mut self) -> String {
        assert_eq!(self.s[self.at], b'"');
        self.at += 1;
        let mut out = String::new();
        loop {
            let c = self.s[self.at];
            self.at += 1;
            match c {
                b'"' => return out,
                b'\\' => {
                    let e = self.s[self.at];
                    self.at += 1;
                    match e {
                        b'n' => out.push('\n'),
                        b'r' => out.push('\r'),
                        b't' => out.push('\t'),
                        b'b' => out.push('\u{8}'),
                        b'f' => out.push('\u{c}'),
                        b'u' => {
                            let hex = std::str::from_utf8(&self.s[self.at..self.at + 4]).unwrap();
                            self.at += 4;
                            let cp = u32::from_str_radix(hex, 16).unwrap();
                            out.push(char::from_u32(cp).unwrap_or('\u{fffd}'));
                        }
                        other => out.push(other as char),
                    }
                }
                _ => {
                    // copy the whole run of plain bytes, which keeps multi-byte utf-8 intact
                    let start = self.at - 1;
                    while self.s[self.at] != b'"' && self.s[self.at] != b'\\' {
                        self.at += 1;
                    }
                    out.push_str(std::str::from_utf8(&self.s[start..self.at]).unwrap());
                }
            }
        }
    }
}

fn quote(out: &mut String, s: &str) {
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\u{8}' => out.push_str("\\b"),
            '\u{c}' => out.push_str("\\f"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
}

fn find(hay: &[u8], needle: &[u8]) -> Option<usize> {
    hay.windows(needle.len()).position(|w| w == needle)
}

// reads a request head; a GET carries no body
fn read_path(s: &mut TcpStream, buf: &mut Vec<u8>) -> String {
    buf.clear();
    let mut chunk = [0u8; 4096];
    while find(buf, b"\r\n\r\n").is_none() {
        let got = s.read(&mut chunk).unwrap();
        assert!(got > 0, "request cut short");
        buf.extend_from_slice(&chunk[..got]);
    }
    let line_end = find(buf, b"\r\n").unwrap();
    let line = std::str::from_utf8(&buf[..line_end]).unwrap();
    line.split(' ').nth(1).unwrap().to_string()
}

fn serve(s: &mut TcpStream, buf: &mut Vec<u8>, label: &str) {
    let path = read_path(s, buf);
    let id: i64 = path[6..].parse().unwrap();
    let mut body = String::with_capacity(96);
    body.push_str("{\"id\":");
    body.push_str(&id.to_string());
    body.push_str(",\"name\":");
    quote(&mut body, &format!("{}-{}", label, id));
    body.push_str(",\"score\":");
    body.push_str(&(id * 3).to_string());
    body.push_str(",\"tags\":[\"a\",\"b\"],\"active\":");
    body.push_str(if id & 1 == 0 { "true" } else { "false" });
    body.push('}');
    let out = format!(
        "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
        body.len(),
        body
    );
    s.write_all(out.as_bytes()).unwrap();
}

fn main() {
    let args: Vec<String> = env::args().collect();
    let n: usize = args[1].parse().unwrap();
    let in_flight: usize = args[2].parse().unwrap();
    let label = &args[3];

    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let mut buf = Vec::new();
    let mut response = Vec::new();
    let mut scores = 0f64;
    let mut names = 0usize;
    let mut i = 0;
    while i < n {
        let k = in_flight.min(n - i);
        let mut clients = Vec::with_capacity(k);
        for j in 0..k {
            let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
            let req = format!(
                "GET /item/{} HTTP/1.1\r\nHost: 127.0.0.1:{}\r\nConnection: close\r\n\r\n",
                i + j,
                port
            );
            s.write_all(req.as_bytes()).unwrap();
            clients.push(s);
        }
        for _ in 0..k {
            let (mut s, _) = listener.accept().unwrap();
            serve(&mut s, &mut buf, label);
        }
        for mut s in clients {
            response.clear();
            s.read_to_end(&mut response).unwrap();
            let end = find(&response, b"\r\n\r\n").unwrap();
            let mut p = Parser {
                s: &response[end + 4..],
                at: 0,
            };
            let Json::Obj(record) = p.value() else {
                panic!("not an object")
            };
            if let Some(Json::Num(score)) = record.get("score") {
                scores += score;
            }
            if let Some(Json::Str(name)) = record.get("name") {
                names += name.encode_utf16().count();
            }
        }
        i += k;
    }
    println!("{} {}", scores, names);
}
