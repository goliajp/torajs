//! What a client connection keeps for TLS 1.2 beside the state.

/// A warning `no_renegotiation` waiting for room in the send buffer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Link12 {
    no_renegotiation_due: bool,
}

impl Link12 {
    pub(super) const fn new() -> Self {
        Link12 {
            no_renegotiation_due: false,
        }
    }

    pub(super) const fn no_renegotiation_due(&self) -> bool {
        self.no_renegotiation_due
    }

    pub(super) fn set_no_renegotiation_due(&mut self, due: bool) {
        self.no_renegotiation_due = due;
    }
}
