//! The names dyld binds in one link: libSystem's for the link's CPU
//! (x86-64's runtime names a few arm64's does not), and libcurl's.

use std::collections::BTreeSet;

use torajs_rtimage::image::{Image, MemberCpus};

use super::dyld_syms::{DyldLib, libcurl_set};
use crate::format::MachOCpu;
use crate::isa_ops::IsaOps;

/// The names dyld binds in a link for one CPU, picked once per member
/// closure.
#[derive(Clone, Copy)]
pub struct DyldNames {
    libsystem: &'static BTreeSet<&'static str>,
}

impl DyldNames {
    pub fn of(cpu: MachOCpu) -> DyldNames {
        DyldNames {
            libsystem: (IsaOps::of(cpu.isa()).macho_libsystem)(),
        }
    }

    /// The names a link of `image`'s members binds: their CPU's, as
    /// the image's header names it. An image of no one CPU gets
    /// arm64's, the names every CPU's runtime binds: a link refuses an
    /// image of several before its closure, and one of none pulls no
    /// member.
    pub(crate) fn of_image(image: &Image<'_>) -> DyldNames {
        let cpu = match image.member_cpus() {
            MemberCpus::One(c) => MachOCpu::from_cputype(c),
            MemberCpus::NoMachO | MemberCpus::Several => None,
        };
        DyldNames::of(cpu.unwrap_or(MachOCpu::Arm64))
    }

    /// The library that binds `name` in this link, if one does
    /// ([`super::dyld_syms::dyld_lib_for`]).
    pub fn lib_for(self, name: &str) -> Option<DyldLib> {
        if self.libsystem.contains(name) {
            Some(DyldLib::LibSystem)
        } else if libcurl_set().contains(name) {
            Some(DyldLib::LibCurl)
        } else {
            None
        }
    }
}
