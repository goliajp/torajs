use super::*;
use crate::directory::{IMAGE_DIRECTORY_ENTRY_IMPORT, IMAGE_DIRECTORY_ENTRY_TLS};

fn sample() -> OptionalHeader64 {
    let mut dirs = [DataDirectory::default(); IMAGE_NUMBEROF_DIRECTORY_ENTRIES];
    dirs[IMAGE_DIRECTORY_ENTRY_IMPORT] = DataDirectory {
        virtual_address: 0x5000,
        size: 0x3c,
    };
    dirs[IMAGE_DIRECTORY_ENTRY_TLS] = DataDirectory {
        virtual_address: 0x4010,
        size: 0x28,
    };
    OptionalHeader64 {
        magic: IMAGE_NT_OPTIONAL_HDR64_MAGIC,
        major_linker_version: 14,
        minor_linker_version: 0,
        size_of_code: 0x1200,
        size_of_initialized_data: 0x800,
        size_of_uninitialized_data: 0,
        address_of_entry_point: 0x1010,
        base_of_code: 0x1000,
        image_base: 0x1_4000_0000,
        section_alignment: 0x1000,
        file_alignment: 0x200,
        major_operating_system_version: 6,
        minor_operating_system_version: 0,
        major_image_version: 0,
        minor_image_version: 0,
        major_subsystem_version: 6,
        minor_subsystem_version: 0,
        win32_version_value: 0,
        size_of_image: 0x6000,
        size_of_headers: 0x400,
        check_sum: 0,
        subsystem: IMAGE_SUBSYSTEM_WINDOWS_CUI,
        dll_characteristics: IMAGE_DLLCHARACTERISTICS_HIGH_ENTROPY_VA
            | IMAGE_DLLCHARACTERISTICS_DYNAMIC_BASE
            | IMAGE_DLLCHARACTERISTICS_NX_COMPAT
            | IMAGE_DLLCHARACTERISTICS_TERMINAL_SERVER_AWARE,
        size_of_stack_reserve: 0x10_0000,
        size_of_stack_commit: 0x1000,
        size_of_heap_reserve: 0x10_0000,
        size_of_heap_commit: 0x1000,
        loader_flags: 0,
        number_of_rva_and_sizes: 16,
        data_directories: dirs,
    }
}

#[test]
fn round_trips_with_every_directory() {
    let h = sample();
    let b = h.to_bytes();
    assert_eq!(b.len(), 240);
    assert_eq!(h.size(), 240);
    assert_eq!(OptionalHeader64::parse(&b), Ok(h));
    assert_eq!(b[..2], [0x0b, 0x02]);
    assert_eq!(b[24..32], 0x1_4000_0000u64.to_le_bytes());
    assert_eq!(b[112 + 8..112 + 16], [0, 0x50, 0, 0, 0x3c, 0, 0, 0]);
}

#[test]
fn reads_only_the_directories_present() {
    let mut h = sample();
    h.number_of_rva_and_sizes = 2;
    h.data_directories[IMAGE_DIRECTORY_ENTRY_TLS] = DataDirectory::default();
    let b = h.to_bytes();
    assert_eq!(h.size(), 128);
    assert_eq!(OptionalHeader64::parse(&b[..128]), Ok(h));
    assert_eq!(
        OptionalHeader64::parse(&b[..127]),
        Err(ParseError::Truncated {
            need: 128,
            got: 127
        })
    );

    // a count past 16 reads 16
    let mut wide = sample();
    wide.number_of_rva_and_sizes = 20;
    assert_eq!(wide.size(), 240);
    assert_eq!(OptionalHeader64::parse(&wide.to_bytes()), Ok(wide));
}

#[test]
fn rejects_what_it_does_not_read() {
    let mut b = sample().to_bytes();
    b[0] = 0x0b;
    b[1] = 0x01;
    assert_eq!(
        OptionalHeader64::parse(&b),
        Err(ParseError::NotPe32Plus(0x10b))
    );
    assert_eq!(
        OptionalHeader64::parse(&sample().to_bytes()[..111]),
        Err(ParseError::Truncated {
            need: 112,
            got: 111
        })
    );
}

#[test]
fn constants_match_the_specification() {
    let subsystems = [
        (IMAGE_SUBSYSTEM_UNKNOWN, 0),
        (IMAGE_SUBSYSTEM_NATIVE, 1),
        (IMAGE_SUBSYSTEM_WINDOWS_GUI, 2),
        (IMAGE_SUBSYSTEM_WINDOWS_CUI, 3),
        (IMAGE_SUBSYSTEM_OS2_CUI, 5),
        (IMAGE_SUBSYSTEM_POSIX_CUI, 7),
        (IMAGE_SUBSYSTEM_NATIVE_WINDOWS, 8),
        (IMAGE_SUBSYSTEM_WINDOWS_CE_GUI, 9),
        (IMAGE_SUBSYSTEM_EFI_APPLICATION, 10),
        (IMAGE_SUBSYSTEM_EFI_BOOT_SERVICE_DRIVER, 11),
        (IMAGE_SUBSYSTEM_EFI_RUNTIME_DRIVER, 12),
        (IMAGE_SUBSYSTEM_EFI_ROM, 13),
        (IMAGE_SUBSYSTEM_XBOX, 14),
        (IMAGE_SUBSYSTEM_WINDOWS_BOOT_APPLICATION, 16),
    ];
    for (c, v) in subsystems {
        assert_eq!(c, v);
    }
    let flags = [
        IMAGE_DLLCHARACTERISTICS_HIGH_ENTROPY_VA,
        IMAGE_DLLCHARACTERISTICS_DYNAMIC_BASE,
        IMAGE_DLLCHARACTERISTICS_FORCE_INTEGRITY,
        IMAGE_DLLCHARACTERISTICS_NX_COMPAT,
        IMAGE_DLLCHARACTERISTICS_NO_ISOLATION,
        IMAGE_DLLCHARACTERISTICS_NO_SEH,
        IMAGE_DLLCHARACTERISTICS_NO_BIND,
        IMAGE_DLLCHARACTERISTICS_APPCONTAINER,
        IMAGE_DLLCHARACTERISTICS_WDM_DRIVER,
        IMAGE_DLLCHARACTERISTICS_GUARD_CF,
        IMAGE_DLLCHARACTERISTICS_TERMINAL_SERVER_AWARE,
    ];
    // 0x0020 up to 0x8000, one bit each; the low five bits are reserved
    for (i, f) in flags.iter().enumerate() {
        assert_eq!(*f, 0x0020 << i);
    }
}
