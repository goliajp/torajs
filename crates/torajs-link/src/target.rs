//! The target an artifact is linked for, parsed from an LLVM-style
//! triple. The enums list only what the linker implements; a triple on
//! the roadmap that is not implemented yet parses to
//! [`TargetError::NotYetSupported`], never to a silent fallback.

use core::fmt;

/// Instruction set of the artifact.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum Isa {
    Aarch64,
    X86_64,
}

/// Operating system the artifact is loaded by.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum Os {
    Darwin,
    Linux,
}

/// Executable format; each variant names one
/// [`crate::format::ObjectFormat`] impl.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum Format {
    MachO,
    Elf64,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub struct Target {
    pub isa: Isa,
    pub os: Os,
    pub format: Format,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TargetError {
    /// Not a triple torajs knows of.
    Unknown(String),
    /// A triple on the roadmap whose linker support is not written yet.
    NotYetSupported(&'static str),
}

/// Every triple that parses to a [`Target`].
pub const SUPPORTED: &[&str] = &[
    "aarch64-apple-darwin",
    "aarch64-unknown-linux-musl",
    "x86_64-unknown-linux-musl",
];

/// Triples on the roadmap: recognized, rejected until implemented.
const PLANNED: &[&str] = &["x86_64-apple-darwin", "x86_64-pc-windows-msvc"];

/// The triple of the machine tr itself runs on, as a `tr build`
/// without `--target` would name it. Linux hosts map to the static
/// musl triple, the libc shape torajs targets there.
const HOST_TRIPLE: &str = if cfg!(all(target_arch = "aarch64", target_vendor = "apple")) {
    "aarch64-apple-darwin"
} else if cfg!(all(target_arch = "x86_64", target_vendor = "apple")) {
    "x86_64-apple-darwin"
} else if cfg!(all(target_arch = "aarch64", target_os = "linux")) {
    "aarch64-unknown-linux-musl"
} else if cfg!(all(target_arch = "x86_64", target_os = "linux")) {
    "x86_64-unknown-linux-musl"
} else if cfg!(all(target_arch = "x86_64", target_os = "windows")) {
    "x86_64-pc-windows-msvc"
} else {
    "unknown-host"
};

impl Target {
    pub fn parse(triple: &str) -> Result<Target, TargetError> {
        match triple {
            "aarch64-apple-darwin" => Ok(Target {
                isa: Isa::Aarch64,
                os: Os::Darwin,
                format: Format::MachO,
            }),
            "aarch64-unknown-linux-musl" => Ok(Target {
                isa: Isa::Aarch64,
                os: Os::Linux,
                format: Format::Elf64,
            }),
            "x86_64-unknown-linux-musl" => Ok(Target {
                isa: Isa::X86_64,
                os: Os::Linux,
                format: Format::Elf64,
            }),
            _ => match PLANNED.iter().find(|p| **p == triple) {
                Some(p) => Err(TargetError::NotYetSupported(p)),
                None => Err(TargetError::Unknown(triple.to_string())),
            },
        }
    }

    /// The default target: the host's own.
    pub fn host() -> Result<Target, TargetError> {
        Target::parse(HOST_TRIPLE)
    }

    pub fn triple(self) -> &'static str {
        match (self.isa, self.os, self.format) {
            (Isa::Aarch64, Os::Darwin, Format::MachO) => "aarch64-apple-darwin",
            (Isa::Aarch64, Os::Linux, Format::Elf64) => "aarch64-unknown-linux-musl",
            (Isa::X86_64, Os::Darwin, Format::MachO) => "x86_64-apple-darwin",
            (Isa::X86_64, Os::Linux, Format::Elf64) => "x86_64-unknown-linux-musl",
            (_, Os::Darwin, Format::Elf64) | (_, Os::Linux, Format::MachO) => {
                unreachable!("no triple pairs that os with that format")
            }
        }
    }
}

impl std::error::Error for TargetError {}

impl core::str::FromStr for Target {
    type Err = TargetError;
    fn from_str(triple: &str) -> Result<Target, TargetError> {
        Target::parse(triple)
    }
}

impl fmt::Display for TargetError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            TargetError::Unknown(t) => write!(
                f,
                "unknown target `{t}` (supported: {})",
                SUPPORTED.join(", ")
            ),
            TargetError::NotYetSupported(t) => write!(
                f,
                "target `{t}` is not yet supported (supported: {})",
                SUPPORTED.join(", ")
            ),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Format, Isa, Os, SUPPORTED, Target, TargetError};

    #[test]
    fn darwin_arm64_parses_and_round_trips() {
        let t = Target::parse("aarch64-apple-darwin").unwrap();
        assert_eq!(
            (t.isa, t.os, t.format),
            (Isa::Aarch64, Os::Darwin, Format::MachO)
        );
        assert_eq!(t.triple(), "aarch64-apple-darwin");
        for s in SUPPORTED {
            assert_eq!(Target::parse(s).unwrap().triple(), *s);
        }
    }

    #[test]
    fn linux_arm64_parses_to_a_static_elf() {
        let t = Target::parse("aarch64-unknown-linux-musl").unwrap();
        assert_eq!(
            (t.isa, t.os, t.format),
            (Isa::Aarch64, Os::Linux, Format::Elf64)
        );
        assert_eq!(t.triple(), "aarch64-unknown-linux-musl");
    }

    #[test]
    fn linux_x86_64_parses_to_a_static_elf() {
        let t = Target::parse("x86_64-unknown-linux-musl").unwrap();
        assert_eq!(
            (t.isa, t.os, t.format),
            (Isa::X86_64, Os::Linux, Format::Elf64)
        );
        assert_eq!(t.triple(), "x86_64-unknown-linux-musl");
    }

    #[test]
    fn roadmap_triples_are_not_yet_supported() {
        let e = Target::parse("x86_64-apple-darwin").unwrap_err();
        assert_eq!(e, TargetError::NotYetSupported("x86_64-apple-darwin"));
        assert!(e.to_string().contains("not yet supported"));
    }

    #[test]
    fn garbage_is_unknown() {
        let e = Target::parse("garbage").unwrap_err();
        assert_eq!(e, TargetError::Unknown("garbage".into()));
        assert!(e.to_string().contains("unknown target `garbage`"));
    }

    #[cfg(all(target_arch = "aarch64", target_vendor = "apple"))]
    #[test]
    fn host_is_darwin_arm64() {
        assert_eq!(Target::host().unwrap().triple(), "aarch64-apple-darwin");
    }
}
