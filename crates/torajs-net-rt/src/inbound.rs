//! The messages arriving on one connection, cut out of its byte stream
//! by torajs-http1: requests on a connection a listener accepted,
//! responses on one the program opened. Pure: bytes in, messages out.

use torajs_http1::{BodyDecoder, BodyKind, Error, Headers, Limits, Progress, RequestHead};
use torajs_http1::{ResponseHead, Version};

/// One whole message: its start line's three parts, whether the
/// connection stays open after it, its field lines and its body.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Message {
    /// A request's method, target and version (`"1.1"`); a response's
    /// status, reason phrase and version.
    pub start: [Vec<u8>; 3],
    pub keep_alive: bool,
    /// Names as received, values as bytes.
    pub headers: Vec<(Vec<u8>, Vec<u8>)>,
    pub body: Vec<u8>,
}

/// Which messages a connection carries.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Side {
    /// Requests, on a connection a listener accepted.
    Server,
    /// Responses to the requests sent, oldest first: the method decides
    /// whether a response has a body.
    Client(Vec<String>),
}

#[derive(Debug)]
enum Stage {
    Head,
    Body(Message, BodyDecoder),
    /// A framing error ended the stream; nothing more is read.
    Failed,
}

/// The reading half of one connection.
#[derive(Debug)]
pub struct Inbound {
    side: Side,
    buf: Vec<u8>,
    stage: Stage,
    /// [`Inbound::take_head`] answers the head of the message being
    /// read, once.
    announce: bool,
}

/// How the connection's end left the message being read.
#[derive(Debug, PartialEq, Eq)]
pub enum End {
    /// Nothing was pending.
    Clean,
    /// A body delimited by the connection's end is now whole.
    Last(Message),
    /// The connection ended inside a message.
    Truncated,
}

impl Inbound {
    pub fn new(side: Side) -> Inbound {
        Inbound {
            side,
            buf: Vec::new(),
            stage: Stage::Head,
            announce: false,
        }
    }

    /// Have [`Inbound::take_head`] answer the head of the next message
    /// whose body is still to come.
    pub fn announce_head(&mut self) {
        self.announce = true;
    }

    /// The head of the message being read, its body still to come and
    /// left out, once after [`Inbound::announce_head`].
    pub fn take_head(&mut self) -> Option<Message> {
        let Stage::Body(msg, _) = &self.stage else {
            return None;
        };
        if !self.announce {
            return None;
        }
        self.announce = false;
        Some(Message {
            start: msg.start.clone(),
            keep_alive: msg.keep_alive,
            headers: msg.headers.clone(),
            body: Vec::new(),
        })
    }

    /// A request was sent on this connection: its response comes next
    /// after those already awaited.
    pub fn expect_response(&mut self, method: &str) {
        if let Side::Client(methods) = &mut self.side {
            methods.push(method.into());
        }
    }

    /// Whether bytes of a message not yet whole have arrived.
    pub fn mid_message(&self) -> bool {
        !self.buf.is_empty() || matches!(self.stage, Stage::Body(..))
    }

    /// Take `input`, answering every message it completes in order. An
    /// error ends the stream for good.
    pub fn feed(&mut self, input: &[u8], out: &mut Vec<Message>) -> Result<(), Error> {
        if matches!(self.stage, Stage::Failed) {
            return Ok(());
        }
        self.buf.extend_from_slice(input);
        let got = self.advance(out);
        if got.is_err() {
            self.stage = Stage::Failed;
            self.buf.clear();
        }
        got
    }

    /// The connection has ended.
    pub fn end(&mut self) -> End {
        match core::mem::replace(&mut self.stage, Stage::Failed) {
            Stage::Head if self.buf.is_empty() => End::Clean,
            Stage::Body(msg, dec) if dec.finish().is_ok() => End::Last(msg),
            Stage::Failed => End::Clean,
            _ => End::Truncated,
        }
    }

    fn advance(&mut self, out: &mut Vec<Message>) -> Result<(), Error> {
        loop {
            match &mut self.stage {
                Stage::Failed => return Ok(()),
                Stage::Head => {
                    let Some((msg, kind)) = self.head()? else {
                        return Ok(());
                    };
                    if kind == BodyKind::Length(0) {
                        out.push(msg);
                        continue;
                    }
                    self.stage = Stage::Body(msg, BodyDecoder::new(kind));
                }
                Stage::Body(msg, dec) => match dec.decode(&self.buf, &mut msg.body)? {
                    Progress::Incomplete => {
                        self.buf.clear();
                        return Ok(());
                    }
                    Progress::Complete { consumed, .. } => {
                        self.buf.drain(..consumed);
                        let Stage::Body(msg, _) = core::mem::replace(&mut self.stage, Stage::Head)
                        else {
                            unreachable!("matched above")
                        };
                        out.push(msg);
                    }
                },
            }
        }
    }

    /// The next head, once whole, with how its body is delimited. An
    /// interim response (1xx other than 101) is skipped.
    fn head(&mut self) -> Result<Option<(Message, BodyKind)>, Error> {
        let limits = Limits::new();
        loop {
            match &mut self.side {
                Side::Server => {
                    let Progress::Complete { consumed, value } =
                        RequestHead::parse(&self.buf, &limits)?
                    else {
                        return Ok(None);
                    };
                    self.buf.drain(..consumed);
                    let start = [
                        value.method().as_bytes().to_vec(),
                        value.target().as_bytes().to_vec(),
                        version(value.version()),
                    ];
                    let msg = message(start, value.keep_alive(), value.headers());
                    return Ok(Some((msg, value.body_kind())));
                }
                Side::Client(methods) => {
                    let Progress::Complete { consumed, value } =
                        ResponseHead::parse(&self.buf, &limits)?
                    else {
                        return Ok(None);
                    };
                    self.buf.drain(..consumed);
                    let status = value.status();
                    if (100..200).contains(&status) && status != 101 {
                        continue;
                    }
                    let method = if methods.is_empty() {
                        String::from("GET")
                    } else {
                        methods.remove(0)
                    };
                    let start = [
                        status.to_string().into_bytes(),
                        value.reason().to_vec(),
                        version(value.version()),
                    ];
                    let kind = value.body_kind(&method);
                    let keep = value.keep_alive() && kind != BodyKind::UntilClose;
                    return Ok(Some((message(start, keep, value.headers()), kind)));
                }
            }
        }
    }
}

fn version(v: Version) -> Vec<u8> {
    match v {
        Version::Http10 => b"1.0".to_vec(),
        Version::Http11 => b"1.1".to_vec(),
    }
}

fn message(start: [Vec<u8>; 3], keep_alive: bool, headers: &Headers) -> Message {
    let headers = headers
        .iter()
        .map(|h| (h.name().as_bytes().to_vec(), h.value().to_vec()))
        .collect();
    Message {
        start,
        keep_alive,
        headers,
        body: Vec::new(),
    }
}
