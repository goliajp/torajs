//! The reader behind [`parse`](super::parse).

use super::{JsonError, JsonErrorKind, JsonString, Object, Value};
use alloc::string::String;
use alloc::vec::Vec;

pub(super) struct Parser<'a> {
    pub(super) text: &'a str,
    /// `text` as bytes
    pub(super) src: &'a [u8],
    pub(super) pos: usize,
}

/// An array or object whose closer has not been read yet; an object
/// holds the key of the member whose value is being read.
enum Open {
    Array(Vec<Value>),
    Object(Object, JsonString),
}

impl Open {
    /// Add a finished member; answers the byte that closes `self`.
    fn push(&mut self, v: Value) -> u8 {
        match self {
            Open::Array(items) => {
                items.push(v);
                b']'
            }
            Open::Object(obj, key) => {
                obj.insert(core::mem::take(key), v);
                b'}'
            }
        }
    }

    fn close(self) -> Value {
        match self {
            Open::Array(items) => Value::Array(items),
            Open::Object(obj, _) => Value::Object(obj),
        }
    }
}

impl Parser<'_> {
    pub(super) fn err(&self, kind: JsonErrorKind) -> JsonError {
        JsonError {
            kind,
            offset: self.pos,
        }
    }

    fn peek(&self) -> Option<u8> {
        self.src.get(self.pos).copied()
    }

    pub(super) fn skip_ws(&mut self) {
        while let Some(b' ' | b'\t' | b'\n' | b'\r') = self.peek() {
            self.pos += 1;
        }
    }

    fn expect(&mut self, b: u8) -> Result<(), JsonError> {
        match self.peek() {
            Some(c) if c == b => {
                self.pos += 1;
                Ok(())
            }
            Some(_) => Err(self.err(JsonErrorKind::UnexpectedByte)),
            None => Err(self.err(JsonErrorKind::UnexpectedEnd)),
        }
    }

    /// One value. Open arrays and objects wait on a heap stack, so the
    /// nesting depth is bounded by memory, not by the call stack.
    pub(super) fn value(&mut self) -> Result<Value, JsonError> {
        let mut open: Vec<Open> = Vec::new();
        loop {
            self.skip_ws();
            let mut done = match self.peek() {
                None => return Err(self.err(JsonErrorKind::UnexpectedEnd)),
                Some(b'{') => {
                    self.pos += 1;
                    self.skip_ws();
                    if self.peek() == Some(b'}') {
                        self.pos += 1;
                        Value::Object(Object::default())
                    } else {
                        let key = self.key()?;
                        open.push(Open::Object(Object::default(), key));
                        continue;
                    }
                }
                Some(b'[') => {
                    self.pos += 1;
                    self.skip_ws();
                    if self.peek() == Some(b']') {
                        self.pos += 1;
                        Value::Array(Vec::new())
                    } else {
                        open.push(Open::Array(Vec::new()));
                        continue;
                    }
                }
                Some(b'"') => Value::String(self.string()?),
                Some(b'-' | b'0'..=b'9') => self.number()?,
                Some(_) => self.literal()?,
            };
            // fold the finished value into the innermost open container,
            // closing containers for as long as their closer follows
            loop {
                let Some(mut top) = open.pop() else {
                    return Ok(done);
                };
                let close = top.push(done);
                self.skip_ws();
                match self.peek() {
                    Some(b',') => {
                        self.pos += 1;
                        if let Open::Object(_, key) = &mut top {
                            self.skip_ws();
                            *key = self.key()?;
                        }
                        open.push(top);
                        break;
                    }
                    Some(c) if c == close => {
                        self.pos += 1;
                        done = top.close();
                    }
                    _ => return Err(self.err(self.end_or(JsonErrorKind::UnexpectedByte))),
                }
            }
        }
    }

    fn literal(&mut self) -> Result<Value, JsonError> {
        for (word, v) in [
            (&b"true"[..], Value::Bool(true)),
            (b"false", Value::Bool(false)),
            (b"null", Value::Null),
        ] {
            if self.src[self.pos..].starts_with(word) {
                self.pos += word.len();
                return Ok(v);
            }
        }
        Err(self.err(JsonErrorKind::UnexpectedByte))
    }

    /// A member's key and the `:` after it.
    fn key(&mut self) -> Result<JsonString, JsonError> {
        if self.peek() != Some(b'"') {
            return Err(self.err(self.end_or(JsonErrorKind::UnexpectedByte)));
        }
        let key = self.string()?;
        self.skip_ws();
        self.expect(b':')?;
        Ok(key)
    }

    fn end_or(&self, kind: JsonErrorKind) -> JsonErrorKind {
        if self.pos >= self.src.len() {
            JsonErrorKind::UnexpectedEnd
        } else {
            kind
        }
    }

    fn digits(&mut self) -> usize {
        let start = self.pos;
        while let Some(b'0'..=b'9') = self.peek() {
            self.pos += 1;
        }
        self.pos - start
    }

    fn number(&mut self) -> Result<Value, JsonError> {
        let start = self.pos;
        if self.peek() == Some(b'-') {
            self.pos += 1;
        }
        match self.peek() {
            Some(b'0') => self.pos += 1,
            Some(b'1'..=b'9') => {
                self.digits();
            }
            _ => return Err(self.err(JsonErrorKind::InvalidNumber)),
        }
        if self.peek() == Some(b'.') {
            self.pos += 1;
            if self.digits() == 0 {
                return Err(self.err(JsonErrorKind::InvalidNumber));
            }
        }
        if let Some(b'e' | b'E') = self.peek() {
            self.pos += 1;
            if let Some(b'+' | b'-') = self.peek() {
                self.pos += 1;
            }
            if self.digits() == 0 {
                return Err(self.err(JsonErrorKind::InvalidNumber));
            }
        }
        // a number is ASCII, so both ends are char boundaries
        Ok(Value::Number(String::from(&self.text[start..self.pos])))
    }

    fn hex4(&mut self) -> Result<u32, JsonError> {
        let mut n = 0u32;
        for _ in 0..4 {
            let d = match self.peek() {
                Some(c @ b'0'..=b'9') => c - b'0',
                Some(c @ b'a'..=b'f') => c - b'a' + 10,
                Some(c @ b'A'..=b'F') => c - b'A' + 10,
                Some(_) => return Err(self.err(JsonErrorKind::InvalidEscape)),
                None => return Err(self.err(JsonErrorKind::UnexpectedEnd)),
            };
            n = n * 16 + u32::from(d);
            self.pos += 1;
        }
        Ok(n)
    }

    /// The code point of a `\u` escape. A high surrogate joins a low
    /// surrogate escape right after it; any other surrogate stays
    /// unpaired, as `JSON.parse` keeps it.
    fn unicode_escape(&mut self) -> Result<u32, JsonError> {
        let hi = self.hex4()?;
        if !(0xD800..=0xDBFF).contains(&hi) {
            return Ok(hi);
        }
        let mark = self.pos;
        if self.src[self.pos..].starts_with(b"\\u") {
            self.pos += 2;
            if let Ok(lo @ 0xDC00..=0xDFFF) = self.hex4() {
                return Ok(0x10000 + ((hi - 0xD800) << 10) + (lo - 0xDC00));
            }
            self.pos = mark;
        }
        Ok(hi)
    }

    fn string(&mut self) -> Result<JsonString, JsonError> {
        self.pos += 1;
        let mut out = JsonString::default();
        loop {
            let run = self.pos;
            while let Some(c) = self.peek() {
                if c == b'"' || c == b'\\' || c < 0x20 {
                    break;
                }
                self.pos += 1;
            }
            // the input is a &str and the run stops only at ASCII bytes, so
            // the slice is on char boundaries
            out.push_str(&self.text[run..self.pos]);
            match self.peek() {
                None => return Err(self.err(JsonErrorKind::UnexpectedEnd)),
                Some(b'"') => {
                    self.pos += 1;
                    return Ok(out);
                }
                Some(b'\\') => {
                    self.pos += 1;
                    let c = match self.peek() {
                        None => return Err(self.err(JsonErrorKind::UnexpectedEnd)),
                        Some(b'"') => '"',
                        Some(b'\\') => '\\',
                        Some(b'/') => '/',
                        Some(b'b') => '\u{8}',
                        Some(b'f') => '\u{c}',
                        Some(b'n') => '\n',
                        Some(b'r') => '\r',
                        Some(b't') => '\t',
                        Some(b'u') => {
                            self.pos += 1;
                            let cp = self.unicode_escape()?;
                            out.push_code_point(cp);
                            continue;
                        }
                        Some(_) => return Err(self.err(JsonErrorKind::InvalidEscape)),
                    };
                    self.pos += 1;
                    out.push_code_point(u32::from(c));
                }
                Some(_) => return Err(self.err(JsonErrorKind::ControlCharacter)),
            }
        }
    }
}
