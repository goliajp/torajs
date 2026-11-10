//! `IMAGE_OPTIONAL_HEADER64` — the PE32+ optional header that follows
//! the COFF file header in an image — with the subsystem values and
//! the DLL characteristics flags.
//!
//! ```text
//!   offset size name                      offset size name
//!     0     2  Magic (0x20b)               56     4  SizeOfImage
//!     2     1  MajorLinkerVersion          60     4  SizeOfHeaders
//!     3     1  MinorLinkerVersion          64     4  CheckSum
//!     4     4  SizeOfCode                  68     2  Subsystem
//!     8     4  SizeOfInitializedData       70     2  DllCharacteristics
//!    12     4  SizeOfUninitializedData     72     8  SizeOfStackReserve
//!    16     4  AddressOfEntryPoint (RVA)   80     8  SizeOfStackCommit
//!    20     4  BaseOfCode (RVA)            88     8  SizeOfHeapReserve
//!    24     8  ImageBase                   96     8  SizeOfHeapCommit
//!    32     4  SectionAlignment           104     4  LoaderFlags
//!    36     4  FileAlignment              108     4  NumberOfRvaAndSizes
//!    40    12  Major/Minor OS, image and  112   8×n  data directories
//!              subsystem versions (u16)
//!    52     4  Win32VersionValue (0)
//! ```
//!
//! PE32 (magic `0x10b`, with `BaseOfData` and 32-bit sizes) is not
//! read: this crate covers 64-bit images only.

use crate::directory::{DataDirectory, IMAGE_NUMBEROF_DIRECTORY_ENTRIES};
use crate::error::{ParseError, need};
use crate::le::{put, u16_at, u32_at, u64_at};

/// `Magic` of a PE32+ image.
pub const IMAGE_NT_OPTIONAL_HDR64_MAGIC: u16 = 0x20b;

/// `Subsystem`: unknown.
pub const IMAGE_SUBSYSTEM_UNKNOWN: u16 = 0;
/// `Subsystem`: device drivers and native Windows processes.
pub const IMAGE_SUBSYSTEM_NATIVE: u16 = 1;
/// `Subsystem`: the Windows graphical user interface.
pub const IMAGE_SUBSYSTEM_WINDOWS_GUI: u16 = 2;
/// `Subsystem`: the Windows character (console) subsystem.
pub const IMAGE_SUBSYSTEM_WINDOWS_CUI: u16 = 3;
/// `Subsystem`: the OS/2 character subsystem.
pub const IMAGE_SUBSYSTEM_OS2_CUI: u16 = 5;
/// `Subsystem`: the POSIX character subsystem.
pub const IMAGE_SUBSYSTEM_POSIX_CUI: u16 = 7;
/// `Subsystem`: native Win9x driver.
pub const IMAGE_SUBSYSTEM_NATIVE_WINDOWS: u16 = 8;
/// `Subsystem`: Windows CE.
pub const IMAGE_SUBSYSTEM_WINDOWS_CE_GUI: u16 = 9;
/// `Subsystem`: an EFI application.
pub const IMAGE_SUBSYSTEM_EFI_APPLICATION: u16 = 10;
/// `Subsystem`: an EFI driver with boot services.
pub const IMAGE_SUBSYSTEM_EFI_BOOT_SERVICE_DRIVER: u16 = 11;
/// `Subsystem`: an EFI driver with run-time services.
pub const IMAGE_SUBSYSTEM_EFI_RUNTIME_DRIVER: u16 = 12;
/// `Subsystem`: an EFI ROM image.
pub const IMAGE_SUBSYSTEM_EFI_ROM: u16 = 13;
/// `Subsystem`: Xbox.
pub const IMAGE_SUBSYSTEM_XBOX: u16 = 14;
/// `Subsystem`: Windows boot application.
pub const IMAGE_SUBSYSTEM_WINDOWS_BOOT_APPLICATION: u16 = 16;

/// The image can take a 64-bit high-entropy ASLR address space.
pub const IMAGE_DLLCHARACTERISTICS_HIGH_ENTROPY_VA: u16 = 0x0020;
/// The image can be relocated at load time (ASLR).
pub const IMAGE_DLLCHARACTERISTICS_DYNAMIC_BASE: u16 = 0x0040;
/// Code integrity checks are enforced.
pub const IMAGE_DLLCHARACTERISTICS_FORCE_INTEGRITY: u16 = 0x0080;
/// The image is compatible with data execution prevention.
pub const IMAGE_DLLCHARACTERISTICS_NX_COMPAT: u16 = 0x0100;
/// Isolation aware, but do not isolate the image.
pub const IMAGE_DLLCHARACTERISTICS_NO_ISOLATION: u16 = 0x0200;
/// Uses no structured exception handling.
pub const IMAGE_DLLCHARACTERISTICS_NO_SEH: u16 = 0x0400;
/// Do not bind the image.
pub const IMAGE_DLLCHARACTERISTICS_NO_BIND: u16 = 0x0800;
/// Must run in an AppContainer.
pub const IMAGE_DLLCHARACTERISTICS_APPCONTAINER: u16 = 0x1000;
/// A WDM driver.
pub const IMAGE_DLLCHARACTERISTICS_WDM_DRIVER: u16 = 0x2000;
/// Supports Control Flow Guard.
pub const IMAGE_DLLCHARACTERISTICS_GUARD_CF: u16 = 0x4000;
/// Terminal Server aware.
pub const IMAGE_DLLCHARACTERISTICS_TERMINAL_SERVER_AWARE: u16 = 0x8000;

/// `IMAGE_OPTIONAL_HEADER64`, field for field.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct OptionalHeader64 {
    /// `Magic`.
    pub magic: u16,
    /// `MajorLinkerVersion`.
    pub major_linker_version: u8,
    /// `MinorLinkerVersion`.
    pub minor_linker_version: u8,
    /// `SizeOfCode`.
    pub size_of_code: u32,
    /// `SizeOfInitializedData`.
    pub size_of_initialized_data: u32,
    /// `SizeOfUninitializedData`.
    pub size_of_uninitialized_data: u32,
    /// `AddressOfEntryPoint`.
    pub address_of_entry_point: u32,
    /// `BaseOfCode`.
    pub base_of_code: u32,
    /// `ImageBase`.
    pub image_base: u64,
    /// `SectionAlignment`.
    pub section_alignment: u32,
    /// `FileAlignment`.
    pub file_alignment: u32,
    /// `MajorOperatingSystemVersion`.
    pub major_operating_system_version: u16,
    /// `MinorOperatingSystemVersion`.
    pub minor_operating_system_version: u16,
    /// `MajorImageVersion`.
    pub major_image_version: u16,
    /// `MinorImageVersion`.
    pub minor_image_version: u16,
    /// `MajorSubsystemVersion`.
    pub major_subsystem_version: u16,
    /// `MinorSubsystemVersion`.
    pub minor_subsystem_version: u16,
    /// `Win32VersionValue`.
    pub win32_version_value: u32,
    /// `SizeOfImage`.
    pub size_of_image: u32,
    /// `SizeOfHeaders`.
    pub size_of_headers: u32,
    /// `CheckSum`.
    pub check_sum: u32,
    /// `Subsystem`.
    pub subsystem: u16,
    /// `DllCharacteristics`.
    pub dll_characteristics: u16,
    /// `SizeOfStackReserve`.
    pub size_of_stack_reserve: u64,
    /// `SizeOfStackCommit`.
    pub size_of_stack_commit: u64,
    /// `SizeOfHeapReserve`.
    pub size_of_heap_reserve: u64,
    /// `SizeOfHeapCommit`.
    pub size_of_heap_commit: u64,
    /// `LoaderFlags`.
    pub loader_flags: u32,
    /// `NumberOfRvaAndSizes`.
    pub number_of_rva_and_sizes: u32,
    /// The data directories; entries at or past
    /// `number_of_rva_and_sizes` are zero.
    pub data_directories: [DataDirectory; IMAGE_NUMBEROF_DIRECTORY_ENTRIES],
}

impl OptionalHeader64 {
    /// Size of the fields before the data directories.
    pub const FIXED_SIZE: usize = 112;
    /// On-disk size with all 16 data directories, the usual
    /// `SizeOfOptionalHeader`.
    pub const SIZE: usize =
        Self::FIXED_SIZE + IMAGE_NUMBEROF_DIRECTORY_ENTRIES * DataDirectory::SIZE;

    /// The directories present on disk: `number_of_rva_and_sizes`,
    /// capped at 16.
    pub fn directory_count(&self) -> usize {
        (self.number_of_rva_and_sizes as usize).min(IMAGE_NUMBEROF_DIRECTORY_ENTRIES)
    }

    /// The bytes this header occupies on disk: the fixed fields and
    /// [`directory_count`](Self::directory_count) directories.
    pub fn size(&self) -> usize {
        Self::FIXED_SIZE + self.directory_count() * DataDirectory::SIZE
    }

    /// Decode the header at the start of `b`, checking the PE32+
    /// magic. Directories past the sixteenth are not read.
    pub fn parse(b: &[u8]) -> Result<Self, ParseError> {
        need(b, 2)?;
        let magic = u16_at(b, 0);
        if magic != IMAGE_NT_OPTIONAL_HDR64_MAGIC {
            return Err(ParseError::NotPe32Plus(magic));
        }
        need(b, Self::FIXED_SIZE)?;
        let mut h = Self {
            magic,
            major_linker_version: b[2],
            minor_linker_version: b[3],
            size_of_code: u32_at(b, 4),
            size_of_initialized_data: u32_at(b, 8),
            size_of_uninitialized_data: u32_at(b, 12),
            address_of_entry_point: u32_at(b, 16),
            base_of_code: u32_at(b, 20),
            image_base: u64_at(b, 24),
            section_alignment: u32_at(b, 32),
            file_alignment: u32_at(b, 36),
            major_operating_system_version: u16_at(b, 40),
            minor_operating_system_version: u16_at(b, 42),
            major_image_version: u16_at(b, 44),
            minor_image_version: u16_at(b, 46),
            major_subsystem_version: u16_at(b, 48),
            minor_subsystem_version: u16_at(b, 50),
            win32_version_value: u32_at(b, 52),
            size_of_image: u32_at(b, 56),
            size_of_headers: u32_at(b, 60),
            check_sum: u32_at(b, 64),
            subsystem: u16_at(b, 68),
            dll_characteristics: u16_at(b, 70),
            size_of_stack_reserve: u64_at(b, 72),
            size_of_stack_commit: u64_at(b, 80),
            size_of_heap_reserve: u64_at(b, 88),
            size_of_heap_commit: u64_at(b, 96),
            loader_flags: u32_at(b, 104),
            number_of_rva_and_sizes: u32_at(b, 108),
            data_directories: [DataDirectory::default(); IMAGE_NUMBEROF_DIRECTORY_ENTRIES],
        };
        need(b, h.size())?;
        for i in 0..h.directory_count() {
            let at = Self::FIXED_SIZE + i * DataDirectory::SIZE;
            h.data_directories[i] = DataDirectory::parse(&b[at..])?;
        }
        Ok(h)
    }

    /// Encode to the on-disk form with all 16 directories; a header
    /// with fewer occupies the first [`size`](Self::size) bytes.
    pub fn to_bytes(&self) -> [u8; Self::SIZE] {
        let mut o = [0u8; Self::SIZE];
        put(&mut o, 0, &self.magic.to_le_bytes());
        o[2] = self.major_linker_version;
        o[3] = self.minor_linker_version;
        put(&mut o, 4, &self.size_of_code.to_le_bytes());
        put(&mut o, 8, &self.size_of_initialized_data.to_le_bytes());
        put(&mut o, 12, &self.size_of_uninitialized_data.to_le_bytes());
        put(&mut o, 16, &self.address_of_entry_point.to_le_bytes());
        put(&mut o, 20, &self.base_of_code.to_le_bytes());
        put(&mut o, 24, &self.image_base.to_le_bytes());
        put(&mut o, 32, &self.section_alignment.to_le_bytes());
        put(&mut o, 36, &self.file_alignment.to_le_bytes());
        let versions = [
            self.major_operating_system_version,
            self.minor_operating_system_version,
            self.major_image_version,
            self.minor_image_version,
            self.major_subsystem_version,
            self.minor_subsystem_version,
        ];
        for (i, v) in versions.iter().enumerate() {
            put(&mut o, 40 + 2 * i, &v.to_le_bytes());
        }
        put(&mut o, 52, &self.win32_version_value.to_le_bytes());
        put(&mut o, 56, &self.size_of_image.to_le_bytes());
        put(&mut o, 60, &self.size_of_headers.to_le_bytes());
        put(&mut o, 64, &self.check_sum.to_le_bytes());
        put(&mut o, 68, &self.subsystem.to_le_bytes());
        put(&mut o, 70, &self.dll_characteristics.to_le_bytes());
        put(&mut o, 72, &self.size_of_stack_reserve.to_le_bytes());
        put(&mut o, 80, &self.size_of_stack_commit.to_le_bytes());
        put(&mut o, 88, &self.size_of_heap_reserve.to_le_bytes());
        put(&mut o, 96, &self.size_of_heap_commit.to_le_bytes());
        put(&mut o, 104, &self.loader_flags.to_le_bytes());
        put(&mut o, 108, &self.number_of_rva_and_sizes.to_le_bytes());
        for (i, d) in self.data_directories.iter().enumerate() {
            put(
                &mut o,
                Self::FIXED_SIZE + i * DataDirectory::SIZE,
                &d.to_bytes(),
            );
        }
        o
    }
}

#[cfg(test)]
mod tests;
