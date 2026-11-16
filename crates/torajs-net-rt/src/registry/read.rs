//! Reading an HTTP connection: everything that has arrived, cut into
//! whole messages, and what the connection's end means for the message
//! being read.

use torajs_syscall::Errno;
use torajs_syscall::spawn::EAGAIN;

use super::io::flush;
use super::{EINTR, Event, Kind, Registry};
use crate::inbound::End;
use crate::stats;

impl Registry {
    pub(super) fn read_all(&mut self, at: usize) {
        let mut chunk = [0u8; 16 * 1024];
        let mut msgs = Vec::new();
        let h = &mut self.handles[at];
        let ended = loop {
            let got = unsafe { torajs_syscall::read(h.fd, &mut chunk) };
            stats::io(&got);
            match got {
                Ok(0) => break Some(0),
                Ok(n) => {
                    if h.inbound.feed(&chunk[..n], &mut msgs).is_err() {
                        break Some(-1);
                    }
                }
                Err(Errno(EAGAIN | EINTR)) => break None,
                Err(Errno(e)) => break Some(e),
            }
        };
        let (id, kind) = (h.id, &h.kind);
        let from = match *kind {
            Kind::Accepted { from } => Some(from),
            _ => None,
        };
        let answered = !msgs.is_empty();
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
                End::Clean if e == 0 && answered => self.handles[at].closing = true,
                _ => self.fail(at, e),
            },
        }
    }
}
