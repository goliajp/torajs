//! How a [`super::Symbol`] holds its text: borrowed when the name is
//! known when tr is compiled, owned otherwise, each owned spelling
//! allocated once at its exact length.

use crate::format::{MachO, ObjectFormat};

#[derive(Clone)]
pub(super) enum Spelling {
    Static(&'static str),
    Owned(Box<str>),
}

impl Spelling {
    #[inline]
    pub(super) fn text(&self) -> &str {
        match self {
            Spelling::Static(text) => text,
            Spelling::Owned(text) => text,
        }
    }
}

/// A C name in Mach-O's spelling (the C name behind Mach-O's `_`),
/// fixed when tr is compiled: a literal, or the Mach-O name of a
/// stand-in, a code generator helper or a runtime static.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct MachoName(&'static str);

impl MachoName {
    /// `macho` must be the Mach-O spelling, never the bare C name.
    pub const fn literal(macho: &'static str) -> Self {
        assert!(
            !macho.is_empty() && macho.as_bytes()[0] == b'_',
            "not a Mach-O C symbol"
        );
        Self(macho)
    }

    pub fn spelled(self) -> &'static str {
        self.0
    }

    pub fn c_name(self) -> &'static str {
        &self.0[MachO::SYMBOL_PREFIX.len()..]
    }

    /// The name as `F` spells it: a suffix of the Mach-O spelling when
    /// `F`'s prefix is a suffix of Mach-O's, as every format's is.
    pub(super) fn spelling<F: ObjectFormat>(self) -> Spelling {
        let c = self.c_name();
        if MachO::SYMBOL_PREFIX.ends_with(F::SYMBOL_PREFIX) {
            Spelling::Static(&self.0[self.0.len() - c.len() - F::SYMBOL_PREFIX.len()..])
        } else {
            Spelling::Owned([F::SYMBOL_PREFIX, c].concat().into_boxed_str())
        }
    }
}

impl From<super::StandIn> for MachoName {
    fn from(which: super::StandIn) -> Self {
        Self::literal(which.macho_name())
    }
}

impl From<torajs_codegen::reloc::CodegenHelper> for MachoName {
    fn from(helper: torajs_codegen::reloc::CodegenHelper) -> Self {
        Self::literal(helper.macho_name())
    }
}

impl From<torajs_core::ssa::RuntimeStatic> for MachoName {
    fn from(slot: torajs_core::ssa::RuntimeStatic) -> Self {
        Self::literal(slot.macho_name())
    }
}

/// The decimal digits of `n`, at the end of `digits`: where they start.
fn decimal(n: u32, digits: &mut [u8; 10]) -> usize {
    let mut at = digits.len();
    let mut rest = n;
    loop {
        at -= 1;
        digits[at] = b'0' + (rest % 10) as u8;
        rest /= 10;
        if rest == 0 {
            break;
        }
    }
    at
}

/// `prefix` then the decimal digits of `n`, allocated once.
pub(super) fn numbered(prefix: &str, n: u32) -> Box<str> {
    let mut digits = [0u8; 10];
    let at = decimal(n, &mut digits);
    let mut text = String::with_capacity(prefix.len() + digits.len() - at);
    text.push_str(prefix);
    text.extend(digits[at..].iter().map(|&d| char::from(d)));
    text.into_boxed_str()
}

/// `prefix`, the decimal digits of `a`, a dot, those of `b`, allocated
/// once.
pub(super) fn numbered_pair(prefix: &str, a: u32, b: u32) -> Box<str> {
    let (mut first, mut second) = ([0u8; 10], [0u8; 10]);
    let (at, bt) = (decimal(a, &mut first), decimal(b, &mut second));
    let len = prefix.len() + first.len() - at + 1 + second.len() - bt;
    let mut text = String::with_capacity(len);
    text.push_str(prefix);
    text.extend(first[at..].iter().map(|&d| char::from(d)));
    text.push('.');
    text.extend(second[bt..].iter().map(|&d| char::from(d)));
    text.into_boxed_str()
}

/// `prefix` then `name`, allocated once.
pub(super) fn prefixed(prefix: &str, name: &str) -> Box<str> {
    [prefix, name].concat().into_boxed_str()
}
