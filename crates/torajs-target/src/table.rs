//! The one table of target triples.

use crate::{Env, Format, Isa, Os, Profile, Status, TargetSpec};

/// Every target triple torajs knows of, implemented ones first.
pub const TABLE: &[TargetSpec] = &[
    TargetSpec {
        triple: "aarch64-apple-darwin",
        isa: Isa::Aarch64,
        os: Os::Darwin,
        env: Env::None,
        format: Format::MachO,
        profile: Profile::Native,
        status: Status::Implemented,
    },
    TargetSpec {
        triple: "aarch64-unknown-linux-musl",
        isa: Isa::Aarch64,
        os: Os::Linux,
        env: Env::Musl,
        format: Format::Elf64,
        profile: Profile::Native,
        status: Status::Implemented,
    },
    TargetSpec {
        triple: "x86_64-unknown-linux-musl",
        isa: Isa::X86_64,
        os: Os::Linux,
        env: Env::Musl,
        format: Format::Elf64,
        profile: Profile::Native,
        status: Status::Implemented,
    },
    TargetSpec {
        triple: "x86_64-apple-darwin",
        isa: Isa::X86_64,
        os: Os::Darwin,
        env: Env::None,
        format: Format::MachO,
        profile: Profile::Native,
        status: Status::Implemented,
    },
    TargetSpec {
        triple: "x86_64-pc-windows-msvc",
        isa: Isa::X86_64,
        os: Os::Windows,
        env: Env::Msvc,
        format: Format::Pe,
        profile: Profile::Native,
        status: Status::Planned,
    },
    TargetSpec {
        triple: "wasm32-wasip2",
        isa: Isa::Wasm32,
        os: Os::Wasi,
        env: Env::None,
        format: Format::WasmComponent,
        profile: Profile::Wasi,
        status: Status::Planned,
    },
    TargetSpec {
        triple: "wasm32-unknown-unknown",
        isa: Isa::Wasm32,
        os: Os::None,
        env: Env::None,
        format: Format::WasmComponent,
        profile: Profile::Freestanding,
        status: Status::Planned,
    },
];
