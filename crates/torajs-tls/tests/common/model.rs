// what one side sends after its Finished in the fuzz driver, and what the
// other must make of it; a test crate takes it with
// `#[path = "common/model.rs"] mod model;` after `mutate` and `plan`
#![allow(dead_code)]

use crate::mutate::{Rng, mutate};
use crate::plan::{MAX_INNER_LEN, inner};

/// One post-handshake `TLSInnerPlaintext`: a ticket, application data, a
/// `KeyUpdate`, an alert or a random handshake message, now and then
/// mutated, with a random inner type and padding now and then.
pub fn post_handshake_record(rng: &mut Rng, nst: &[u8]) -> Vec<u8> {
    let (mut content, ty) = match rng.below(8) {
        0 | 1 => (nst.to_vec(), 22),
        2 | 3 => {
            let n = rng.below(300);
            (rng.bytes(n), 23)
        }
        4 => (vec![24, 0, 0, 1, rng.below(3) as u8], 22),
        5 => (vec![1, 0], 21),
        6 => (vec![rng.byte(), rng.byte()], 21),
        _ => {
            let n = rng.below(20);
            let body = rng.bytes(n);
            let mut m = vec![rng.byte(), 0, 0, body.len() as u8];
            m.extend(body);
            (m, 22)
        }
    };
    if rng.chance(1, 3) {
        mutate(rng, &mut content, &[nst], 3);
    }
    inner(rng, &content, ty)
}

/// What the client must make of the records the server protects after
/// its `Finished`, taken one at a time.
pub struct Expect {
    /// The ticket the server sends; `None` in a server's view of the
    /// client, which sends no ticket (§4.6.1).
    nst: Option<Vec<u8>>,
    /// The application data the client may hand out, in order.
    pub data: Vec<u8>,
    /// Whether the client must take every record so far as this model
    /// does; false once one leaves the outcome to the client's judgement,
    /// such as a changed ticket.
    pub certain: bool,
    /// False once a record ends what the client may hand out: an error
    /// it must raise, or `close_notify`.
    open: bool,
    /// Handshake bytes waiting for the rest of their message.
    hs: Vec<u8>,
}

impl Expect {
    pub fn new(nst: &[u8]) -> Self {
        Expect::with_ticket(Some(nst))
    }

    /// What a server must make of the records the client protects after
    /// its `Finished`, where a ticket is an unexpected message.
    pub fn of_client() -> Self {
        Expect::with_ticket(None)
    }

    fn with_ticket(nst: Option<&[u8]>) -> Self {
        Expect {
            nst: nst.map(<[u8]>::to_vec),
            data: Vec::new(),
            certain: true,
            open: true,
            hs: Vec::new(),
        }
    }

    /// Takes one `TLSInnerPlaintext`; true when it ends with a
    /// `KeyUpdate`, after which the server protects under its next key.
    pub fn record(&mut self, inner: &[u8]) -> bool {
        if !self.open {
            return false;
        }
        // the content type is the last non-zero byte (§5.4)
        let end = inner.iter().rposition(|&b| b != 0);
        let Some(end) = end.filter(|_| inner.len() <= MAX_INNER_LEN) else {
            self.open = false;
            return false;
        };
        let content = &inner[..end];
        match inner[end] {
            // no other record may come between the parts of a handshake
            // message (§5.1)
            23 if self.hs.is_empty() => self.data.extend_from_slice(content),
            // user_canceled, at either level: no error, and whether more
            // may follow is not this model's to say (§6.1)
            21 if self.hs.is_empty() && content.len() == 2 && content[1] == 90 => {
                self.certain = false;
            }
            22 if !content.is_empty() => return self.handshake(content),
            // close_notify, an error alert, an empty or misplaced record
            _ => self.open = false,
        }
        false
    }

    fn handshake(&mut self, content: &[u8]) -> bool {
        self.hs.extend_from_slice(content);
        let mut update = false;
        while self.hs.len() >= 4 {
            let len = usize::from(self.hs[1]) << 16 | usize::from(self.hs[2]) << 8;
            let len = 4 + (len | usize::from(self.hs[3]));
            if self.hs.len() < len {
                break;
            }
            let message: Vec<u8> = self.hs.drain(..len).collect();
            match message[0] {
                // a ticket the client may take or refuse
                4 if self.nst.as_ref().is_some_and(|nst| message != *nst) => {
                    self.certain = false;
                }
                4 if self.nst.is_some() => {}
                // KeyUpdate ends its record (§5.1), and asks for an
                // update or not (§4.6.3)
                24 if len == 5 && message[4] <= 1 && self.hs.is_empty() => update = true,
                _ => {
                    self.open = false;
                    return false;
                }
            }
        }
        // a message spanning records may exceed what the receive buffer
        // holds
        if !self.hs.is_empty() {
            self.certain = false;
        }
        update
    }
}
