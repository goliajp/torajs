use std::hint::black_box;

struct Record {
    id: i64,
    name: &'static str,
    score: i64,
    active: bool,
}

fn make_record(i: i64) -> Box<Record> {
    Box::new(Record {
        id: i,
        name: "row",
        score: i * 7,
        active: (i & 1) == 0,
    })
}

// QuoteJSONString: escape '"', '\\' and control chars; a run of bytes that
// needs no escape is copied in one piece
fn quote(out: &mut String, s: &str) {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    out.push('"');
    let mut start = 0;
    for (k, &b) in s.as_bytes().iter().enumerate() {
        let esc = match b {
            b'"' => "\\\"",
            b'\\' => "\\\\",
            b'\n' => "\\n",
            b'\r' => "\\r",
            b'\t' => "\\t",
            0x08 => "\\b",
            0x0c => "\\f",
            0x00..=0x1f => "",
            _ => continue,
        };
        out.push_str(&s[start..k]);
        if esc.is_empty() {
            out.push_str("\\u00");
            out.push(HEX[(b >> 4) as usize] as char);
            out.push(HEX[(b & 15) as usize] as char);
        } else {
            out.push_str(esc);
        }
        start = k + 1;
    }
    out.push_str(&s[start..]);
    out.push('"');
}

// decimal digits written right to left into a stack buffer
fn push_int(out: &mut String, v: i64) {
    let mut buf = [0u8; 20];
    let mut pos = buf.len();
    let mut u = v.unsigned_abs();
    loop {
        pos -= 1;
        buf[pos] = b'0' + (u % 10) as u8;
        u /= 10;
        if u == 0 {
            break;
        }
    }
    if v < 0 {
        out.push('-');
    }
    for &d in &buf[pos..] {
        out.push(d as char);
    }
}

// the key order and value kinds are fixed by the struct; JSON.stringify
// discovers both at run time
fn stringify(r: &Record) -> String {
    let mut out = String::with_capacity(64);
    out.push('{');
    quote(&mut out, "id");
    out.push(':');
    push_int(&mut out, r.id);
    out.push(',');
    quote(&mut out, "name");
    out.push(':');
    quote(&mut out, r.name);
    out.push(',');
    quote(&mut out, "score");
    out.push(':');
    push_int(&mut out, r.score);
    out.push(',');
    quote(&mut out, "active");
    out.push(':');
    out.push_str(if r.active { "true" } else { "false" });
    out.push('}');
    out
}

fn main() {
    let mut args = std::env::args().skip(1);
    let mut total: i64 = 0;
    let n: i64 = args.next().unwrap().parse().unwrap();
    for i in 0..n {
        // black_box keeps the record allocation, which LLVM would otherwise elide
        let r = black_box(make_record(i));
        let s = stringify(&r);
        total = total + s.len() as i64;
    }
    println!("{}", total);
}
