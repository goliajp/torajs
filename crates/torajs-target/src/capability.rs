//! Host capabilities and sets of them.

use core::fmt;
use core::ops::{BitAnd, BitOr, Sub};

/// A host capability a program can reach: a whole class of host
/// operations, not a per-path or per-host grant.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(u8)]
pub enum Capability {
    /// Reading files and directories.
    FsRead,
    /// Creating, writing and removing files and directories.
    FsWrite,
    /// Outbound network connections.
    NetOut,
    /// Accepting network connections.
    NetListen,
    /// Reading the process environment.
    Env,
    /// Starting other processes.
    Spawn,
    /// Calling foreign code.
    Ffi,
}

impl Capability {
    /// Every capability, in bit order.
    pub const ALL: [Capability; 7] = [
        Capability::FsRead,
        Capability::FsWrite,
        Capability::NetOut,
        Capability::NetListen,
        Capability::Env,
        Capability::Spawn,
        Capability::Ffi,
    ];

    /// The capability's name (`fs-read`, `net-out`, …).
    pub const fn name(self) -> &'static str {
        match self {
            Capability::FsRead => "fs-read",
            Capability::FsWrite => "fs-write",
            Capability::NetOut => "net-out",
            Capability::NetListen => "net-listen",
            Capability::Env => "env",
            Capability::Spawn => "spawn",
            Capability::Ffi => "ffi",
        }
    }

    /// The capability `name` names.
    pub fn from_name(name: &str) -> Option<Capability> {
        Capability::ALL.into_iter().find(|c| c.name() == name)
    }

    const fn bit(self) -> u32 {
        1 << self as u8
    }
}

impl fmt::Display for Capability {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

/// A set of [`Capability`] values.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash, Default)]
#[repr(transparent)]
pub struct CapabilitySet(u32);

impl CapabilitySet {
    /// No capability.
    pub const fn empty() -> CapabilitySet {
        CapabilitySet(0)
    }

    /// Every capability.
    pub const fn all() -> CapabilitySet {
        CapabilitySet((1 << Capability::ALL.len()) - 1)
    }

    /// The set holding only `c`.
    pub const fn of(c: Capability) -> CapabilitySet {
        CapabilitySet(c.bit())
    }

    /// This set with `c` added.
    pub const fn with(self, c: Capability) -> CapabilitySet {
        CapabilitySet(self.0 | c.bit())
    }

    /// Whether `c` is in the set.
    pub const fn contains(self, c: Capability) -> bool {
        self.0 & c.bit() != 0
    }

    /// The capabilities in either set.
    pub const fn union(self, other: CapabilitySet) -> CapabilitySet {
        CapabilitySet(self.0 | other.0)
    }

    /// The capabilities in both sets.
    pub const fn intersection(self, other: CapabilitySet) -> CapabilitySet {
        CapabilitySet(self.0 & other.0)
    }

    /// The capabilities in this set and not in `other`.
    pub const fn difference(self, other: CapabilitySet) -> CapabilitySet {
        CapabilitySet(self.0 & !other.0)
    }

    /// Whether the set is empty.
    pub const fn is_empty(self) -> bool {
        self.0 == 0
    }

    /// How many capabilities the set holds.
    pub const fn len(self) -> u32 {
        self.0.count_ones()
    }

    /// The capabilities in the set, in bit order.
    pub fn iter(self) -> Iter {
        Iter { set: self, next: 0 }
    }
}

impl BitOr for CapabilitySet {
    type Output = CapabilitySet;
    fn bitor(self, rhs: CapabilitySet) -> CapabilitySet {
        self.union(rhs)
    }
}

impl BitAnd for CapabilitySet {
    type Output = CapabilitySet;
    fn bitand(self, rhs: CapabilitySet) -> CapabilitySet {
        self.intersection(rhs)
    }
}

impl Sub for CapabilitySet {
    type Output = CapabilitySet;
    fn sub(self, rhs: CapabilitySet) -> CapabilitySet {
        self.difference(rhs)
    }
}

impl FromIterator<Capability> for CapabilitySet {
    fn from_iter<I: IntoIterator<Item = Capability>>(iter: I) -> CapabilitySet {
        iter.into_iter()
            .fold(CapabilitySet::empty(), CapabilitySet::with)
    }
}

impl IntoIterator for CapabilitySet {
    type Item = Capability;
    type IntoIter = Iter;
    fn into_iter(self) -> Iter {
        self.iter()
    }
}

/// Comma-separated names in bit order (`fs-read,net-out`); empty for
/// the empty set.
impl fmt::Display for CapabilitySet {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (i, c) in self.iter().enumerate() {
            if i > 0 {
                f.write_str(",")?;
            }
            f.write_str(c.name())?;
        }
        Ok(())
    }
}

/// Iterator over a [`CapabilitySet`], in bit order.
#[derive(Clone, Debug)]
pub struct Iter {
    set: CapabilitySet,
    next: usize,
}

impl Iterator for Iter {
    type Item = Capability;
    fn next(&mut self) -> Option<Capability> {
        while self.next < Capability::ALL.len() {
            let c = Capability::ALL[self.next];
            self.next += 1;
            if self.set.contains(c) {
                return Some(c);
            }
        }
        None
    }
}
