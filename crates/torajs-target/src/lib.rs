//! Compilation targets as data.
//!
//! [`TABLE`] lists every target triple the toolchain knows of, one
//! [`TargetSpec`] row each: instruction set, operating system,
//! environment, executable format, host profile and support status.
//! A [`Target`] is a row of that table; parsing a triple, finding the
//! host's target and listing the implemented ones all read it, so no
//! triple is spelled anywhere else. A triple on the roadmap that is not
//! implemented yet parses to [`TargetError::NotYetSupported`], never to
//! a silent fallback.
//!
//! [`Profile`] is the kind of host a target's programs run under, and
//! [`Profile::available`] the [`CapabilitySet`] of host capabilities
//! that host can offer.
//!
//! `no_std` without `alloc`, no dependencies, no `unsafe`.
//!
//! ```
//! use torajs_target::{Capability, Format, Profile, Target, TargetError};
//!
//! let t: Target = "aarch64-unknown-linux-musl".parse().unwrap();
//! assert_eq!(t.format(), Format::Elf64);
//! assert_eq!(t.profile(), Profile::Native);
//! assert!(t.profile().available().contains(Capability::Spawn));
//! assert_eq!(
//!     Target::parse("wasm32-wasip2"),
//!     Err(TargetError::NotYetSupported("wasm32-wasip2"))
//! );
//! ```

#![no_std]
#![forbid(unsafe_code)]
#![deny(missing_docs, missing_debug_implementations)]

mod capability;
mod table;

use core::fmt;

pub use capability::{Capability, CapabilitySet, Iter as CapabilityIter};
pub use table::TABLE;

/// Instruction set of the artifact.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum Isa {
    /// Arm A64.
    Aarch64,
    /// x86-64.
    X86_64,
    /// WebAssembly with 32-bit memories.
    Wasm32,
}

/// Operating system the artifact is loaded by.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum Os {
    /// macOS (`apple-darwin`).
    Darwin,
    /// Linux.
    Linux,
    /// Windows.
    Windows,
    /// A WASI host.
    Wasi,
    /// No operating system: whatever embeds the artifact is its host.
    None,
}

/// Environment, the last component of a triple.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum Env {
    /// Static executables with no libc linked in; the runtime supplies
    /// the libc names it needs itself.
    Musl,
    /// The Microsoft C runtime ABI.
    Msvc,
    /// The triple names no environment.
    None,
}

/// Executable format.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum Format {
    /// Mach-O.
    MachO,
    /// 64-bit ELF.
    Elf64,
    /// PE / COFF.
    Pe,
    /// A WebAssembly component.
    WasmComponent,
}

/// The kind of host a target's programs run under; it decides which
/// host capabilities exist at all ([`Profile::available`]). The default
/// is [`Profile::Native`], the profile of every implemented target.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash)]
pub enum Profile {
    /// A full operating system.
    #[default]
    Native,
    /// A WASI host: files, sockets and the environment through WASI
    /// interfaces, no processes.
    Wasi,
    /// No host interface of its own; the embedder supplies everything.
    Freestanding,
}

impl Profile {
    /// The host capabilities a program of this profile can reach. A
    /// capability outside the set does not exist on that host, as
    /// opposed to existing and being denied.
    pub const fn available(self) -> CapabilitySet {
        match self {
            Profile::Native => CapabilitySet::all(),
            Profile::Wasi => CapabilitySet::empty()
                .with(Capability::FsRead)
                .with(Capability::FsWrite)
                .with(Capability::NetOut)
                .with(Capability::NetListen)
                .with(Capability::Env),
            Profile::Freestanding => CapabilitySet::empty(),
        }
    }

    /// The package `exports` / `imports` conditions a program of this
    /// profile matches by default, in order. Freestanding drops `node`:
    /// no Node host is there to satisfy a `node` branch. No profile
    /// matches `browser`; a program meant for one adds it with
    /// `--conditions`.
    pub const fn conditions(self) -> &'static [&'static str] {
        match self {
            Profile::Native | Profile::Wasi => &["torajs", "node", "import", "module-sync"],
            Profile::Freestanding => &["torajs", "import", "module-sync"],
        }
    }

    /// The profile's name, as `--print-targets` shows it.
    pub const fn name(self) -> &'static str {
        match self {
            Profile::Native => "native",
            Profile::Wasi => "wasi",
            Profile::Freestanding => "freestanding",
        }
    }
}

/// Whether the toolchain can build for a target yet.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum Status {
    /// Artifacts for it can be built.
    Implemented,
    /// On the roadmap: recognized, rejected until implemented.
    Planned,
}

/// One row of [`TABLE`].
#[derive(Debug, PartialEq, Eq, Hash)]
pub struct TargetSpec {
    /// The Rust-style target triple.
    pub triple: &'static str,
    /// Instruction set.
    pub isa: Isa,
    /// Operating system.
    pub os: Os,
    /// Environment.
    pub env: Env,
    /// Executable format.
    pub format: Format,
    /// Host profile.
    pub profile: Profile,
    /// Implemented or planned.
    pub status: Status,
}

impl TargetSpec {
    /// The row of [`TABLE`] that `triple` names, whatever its status.
    pub fn lookup(triple: &str) -> Option<&'static TargetSpec> {
        TABLE.iter().find(|s| s.triple == triple)
    }
}

/// An implemented target: a row of [`TABLE`] whose status is
/// [`Status::Implemented`].
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub struct Target(&'static TargetSpec);

impl Target {
    /// The target `triple` names.
    pub fn parse(triple: &str) -> Result<Target, TargetError> {
        match TargetSpec::lookup(triple) {
            Some(spec) => Target::of(spec),
            None => Err(TargetError::Unknown),
        }
    }

    /// The default target: the host's own. Linux hosts map to the
    /// static musl triple, the only Linux environment torajs builds
    /// for.
    pub fn host() -> Result<Target, TargetError> {
        match HOST {
            Some(spec) => Target::of(spec),
            None => Err(TargetError::UnknownHost),
        }
    }

    fn of(spec: &'static TargetSpec) -> Result<Target, TargetError> {
        match spec.status {
            Status::Implemented => Ok(Target(spec)),
            Status::Planned => Err(TargetError::NotYetSupported(spec.triple)),
        }
    }

    /// The target's row of [`TABLE`].
    pub const fn spec(self) -> &'static TargetSpec {
        self.0
    }

    /// The target triple.
    pub const fn triple(self) -> &'static str {
        self.0.triple
    }

    /// Instruction set.
    pub const fn isa(self) -> Isa {
        self.0.isa
    }

    /// Operating system.
    pub const fn os(self) -> Os {
        self.0.os
    }

    /// Environment.
    pub const fn env(self) -> Env {
        self.0.env
    }

    /// Executable format.
    pub const fn format(self) -> Format {
        self.0.format
    }

    /// Host profile.
    pub const fn profile(self) -> Profile {
        self.0.profile
    }
}

impl core::str::FromStr for Target {
    type Err = TargetError;
    fn from_str(triple: &str) -> Result<Target, TargetError> {
        Target::parse(triple)
    }
}

impl fmt::Display for Target {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.0.triple)
    }
}

/// Every implemented target, in [`TABLE`] order.
pub fn implemented() -> impl Iterator<Item = Target> {
    TABLE
        .iter()
        .filter(|s| s.status == Status::Implemented)
        .map(Target)
}

/// The implemented triples, comma separated, for messages.
#[derive(Copy, Clone, Debug)]
pub struct Implemented;

impl fmt::Display for Implemented {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (i, t) in implemented().enumerate() {
            if i > 0 {
                f.write_str(", ")?;
            }
            f.write_str(t.triple())?;
        }
        Ok(())
    }
}

/// Why a triple names no [`Target`].
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum TargetError {
    /// Not a triple torajs knows of.
    Unknown,
    /// A triple on the roadmap whose support is not written yet.
    NotYetSupported(&'static str),
    /// The host is not a target torajs knows of.
    UnknownHost,
}

impl fmt::Display for TargetError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            TargetError::Unknown => write!(f, "unknown target (supported: {Implemented})"),
            TargetError::NotYetSupported(t) => {
                write!(
                    f,
                    "target `{t}` is not yet supported (supported: {Implemented})"
                )
            }
            TargetError::UnknownHost => write!(
                f,
                "the host is not a target torajs knows of (supported: {Implemented})"
            ),
        }
    }
}

impl core::error::Error for TargetError {}

const HOST_ISA: Option<Isa> = if cfg!(target_arch = "aarch64") {
    Some(Isa::Aarch64)
} else if cfg!(target_arch = "x86_64") {
    Some(Isa::X86_64)
} else {
    None
};

const HOST_OS: Option<Os> = if cfg!(target_vendor = "apple") {
    Some(Os::Darwin)
} else if cfg!(target_os = "linux") {
    Some(Os::Linux)
} else if cfg!(target_os = "windows") {
    Some(Os::Windows)
} else {
    None
};

/// The row of the host this crate is compiled for, whatever its status.
const HOST: Option<&'static TargetSpec> = match (HOST_ISA, HOST_OS) {
    (Some(isa), Some(os)) => find(isa, os),
    _ => None,
};

/// The row for `isa` on `os`; on Linux that is the static musl row.
const fn find(isa: Isa, os: Os) -> Option<&'static TargetSpec> {
    let env = match os {
        Os::Linux => Env::Musl,
        Os::Windows => Env::Msvc,
        Os::Darwin | Os::Wasi | Os::None => Env::None,
    };
    let mut i = 0;
    while i < TABLE.len() {
        let s = &TABLE[i];
        if s.isa as u8 == isa as u8 && s.os as u8 == os as u8 && s.env as u8 == env as u8 {
            return Some(s);
        }
        i += 1;
    }
    None
}

#[cfg(test)]
mod tests;
