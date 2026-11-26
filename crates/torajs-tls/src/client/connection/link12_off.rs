//! Without the `tls12` feature a client connection keeps nothing for
//! TLS 1.2, in no bytes.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Link12;

impl Link12 {
    pub(super) const fn new() -> Self {
        Link12
    }

    pub(super) const fn no_renegotiation_due(&self) -> bool {
        false
    }

    pub(super) fn set_no_renegotiation_due(&mut self, _: bool) {}
}
