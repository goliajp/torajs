//! Without the `tls12` feature a configuration offers TLS 1.3 alone, and
//! what it would offer of TLS 1.2 takes no bytes.

use core::fmt;
use core::marker::PhantomData;

use crate::cipher_suite::CipherSuite;

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub(super) struct Tls12Offer<'a>(PhantomData<&'a [CipherSuite]>);

// only the type's name, which prints nothing of a field that holds nothing
impl fmt::Debug for Tls12Offer<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Tls12Offer")
    }
}

impl<'a> Tls12Offer<'a> {
    pub(super) const NONE: Self = Tls12Offer(PhantomData);

    pub(super) const fn suites(&self) -> Option<&'a [CipherSuite]> {
        None
    }
}
