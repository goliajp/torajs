//! Where the open handles are kept: adding one, finding one by its id,
//! and dropping those the program is done with.

use torajs_syscall::close;

use super::io::linger;
use super::{Handle, Kind, Registry};
use crate::inbound::{Inbound, Side};

impl Registry {
    pub(super) fn add(&mut self, fd: i32, kind: Kind, side: Side) -> u32 {
        let id = self.next_id;
        self.next_id += 1;
        self.handles.push(Handle {
            id,
            fd,
            kind,
            inbound: Inbound::new(side),
            out: Vec::new(),
            closing: false,
            drain: false,
            own: false,
            stream: None,
        });
        id
    }

    pub(super) fn at(&self, id: u32) -> Option<usize> {
        self.handles.iter().position(|h| h.id == id)
    }

    /// Drop every closing handle whose output is written. A connection
    /// ends its writing side first, so the peer reads everything
    /// before the end.
    pub(super) fn reap(&mut self) {
        self.handles.retain(|h| {
            let gone = h.closing && h.out.is_empty();
            if gone {
                if !matches!(h.kind, Kind::Listener { .. }) {
                    linger(h.fd);
                }
                let _ = close(h.fd);
            }
            !gone
        });
    }
}
