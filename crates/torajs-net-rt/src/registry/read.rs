//! Reading an HTTP connection: what one read completion brought, cut
//! into whole messages, and what the connection's end means for the
//! message being read.

use super::io::flush;
use super::{Event, Kind, Registry};
use crate::inbound::End;

impl Registry {
    /// A read completion of the HTTP connection at `at`: `res` bytes at
    /// `buf` (valid only during the call), the peer's end (0) or
    /// `-errno`.
    pub(super) fn received(&mut self, at: usize, res: i64, buf: *const u8) {
        let mut msgs = Vec::new();
        let h = &mut self.handles[at];
        let ended = if res > 0 {
            let bytes = unsafe { core::slice::from_raw_parts(buf, res as usize) };
            if h.inbound.feed(bytes, &mut msgs).is_err() {
                Some(-1)
            } else {
                None
            }
        } else if res == 0 {
            Some(0)
        } else {
            Some(-res as i32)
        };
        let (id, kind) = (h.id, &h.kind);
        let from = match *kind {
            Kind::Accepted { from } => Some(from),
            _ => None,
        };
        if from.is_none() && !msgs.is_empty() {
            self.handles[at].answered = true;
        }
        for msg in msgs {
            let event = match from {
                Some(from) => Event::Request {
                    conn: id,
                    from,
                    msg,
                },
                None => Event::Response { conn: id, msg },
            };
            self.emit(at, event);
        }
        if self.handles[at].own {
            self.headed(at);
        }
        match (ended, from) {
            (None, _) => {}
            // a request that is not HTTP is answered and the connection ended
            (Some(-1), Some(_)) => {
                let h = &mut self.handles[at];
                h.out
                    .extend_from_slice(b"HTTP/1.1 400 Bad Request\r\nConnection: close\r\n\r\n");
                h.closing = true;
                let _ = flush(h);
                self.ready.push_back(Event::Closed { conn: id });
            }
            (Some(_), Some(_)) => {
                self.handles[at].closing = true;
                self.handles[at].out.clear();
                self.ready.push_back(Event::Closed { conn: id });
            }
            (Some(e), None) => match self.handles[at].inbound.end() {
                End::Last(msg) => {
                    self.handles[at].closing = true;
                    self.emit(at, Event::Response { conn: id, msg });
                }
                // a peer that ends before any response is a hang-up
                End::Clean if e == 0 && self.handles[at].answered => {
                    self.handles[at].closing = true
                }
                _ => self.fail(at, e),
            },
        }
    }
}
