//! The CPU a Mach-O image is for. It is the header's `cputype`, and it
//! is also how a member's relocation types are numbered: the same
//! `r_type` value means different relocations on different CPUs, so
//! nothing reads one without knowing the member's CPU.

use torajs_macho::{
    CPU_SUBTYPE_ARM64_ALL, CPU_SUBTYPE_X86_64_ALL, CPU_TYPE_ARM64, CPU_TYPE_X86_64,
};
use torajs_target::Isa;

#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub enum MachOCpu {
    #[default]
    Arm64,
    X86_64,
}

impl MachOCpu {
    /// The header's `cputype`.
    pub const fn cputype(self) -> u32 {
        match self {
            MachOCpu::Arm64 => CPU_TYPE_ARM64,
            MachOCpu::X86_64 => CPU_TYPE_X86_64,
        }
    }

    /// The header's `cpusubtype`: the generic one, which runs on every
    /// CPU of the family.
    pub const fn cpusubtype(self) -> u32 {
        match self {
            MachOCpu::Arm64 => CPU_SUBTYPE_ARM64_ALL,
            MachOCpu::X86_64 => CPU_SUBTYPE_X86_64_ALL,
        }
    }

    /// The CPU a header's `cputype` names; `None` for one the link
    /// has no CPU for.
    pub const fn from_cputype(cputype: u32) -> Option<Self> {
        match cputype {
            CPU_TYPE_ARM64 => Some(MachOCpu::Arm64),
            CPU_TYPE_X86_64 => Some(MachOCpu::X86_64),
            _ => None,
        }
    }

    /// The CPU a Mach-O image for `isa` is for; `None` for one no
    /// Mach-O image is linked for.
    pub const fn for_isa(isa: Isa) -> Option<Self> {
        match isa {
            Isa::Aarch64 => Some(MachOCpu::Arm64),
            Isa::X86_64 => Some(MachOCpu::X86_64),
            Isa::Wasm32 => None,
        }
    }

    pub const fn isa(self) -> Isa {
        match self {
            MachOCpu::Arm64 => Isa::Aarch64,
            MachOCpu::X86_64 => Isa::X86_64,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::MachOCpu;

    #[test]
    fn a_cputype_reads_back_as_its_cpu() {
        for cpu in [MachOCpu::Arm64, MachOCpu::X86_64] {
            assert_eq!(MachOCpu::from_cputype(cpu.cputype()), Some(cpu));
        }
        assert_eq!(MachOCpu::from_cputype(0x0100_0012), None);
        assert_eq!(MachOCpu::from_cputype(0), None);
        for cpu in [MachOCpu::Arm64, MachOCpu::X86_64] {
            assert_eq!(MachOCpu::for_isa(cpu.isa()), Some(cpu));
        }
        assert_eq!(MachOCpu::for_isa(torajs_target::Isa::Wasm32), None);
    }
}
