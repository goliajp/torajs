//! In-house Mach-O 64 object writer for the torajs AOT pipeline.
//!
//! `torajs_obj` is the bridge from per-function `CompiledFunction`
//! byte streams (produced by [`torajs_codegen`]) to a single object
//! file that [`torajs_link`] can consume alongside the
//! pre-built staticlibs (panic_runtime, mmalloc, syscall, str, arr,
//! …) to produce the final `tr` binary. No `object` / `goblin` dep —
//! every byte is written by hand against the Apple
//! `mach-o/loader.h` ABI spec.
//!
//! What it writes:
//!
//! - the Mach-O 64-bit fixed header (`mach_header_64` matches the
//!   byte pattern `otool -h` decodes for an empty `MH_OBJECT`
//!   produced by `clang -c /dev/null`).
//! - an `LC_SEGMENT_64` load command with a `__TEXT,__text` section
//!   carrying the concatenated `CompiledFunction.bytes`.
//! - `LC_SYMTAB` + the dual string table (sym names + `__strings`).
//! - relocation entries translating `torajs_codegen::Reloc` into
//!   Mach-O `relocation_info` / `scattered_relocation_info` records.
//!
//! The crate is `#![deny(unsafe_code)]` — Mach-O writing is pure
//! byte-stream arithmetic, no FFI / raw-pointer work. The byte
//! writer (`write::u32_le` / `u64_le` / `bytes`) is the single
//! "host-byte-order → little-endian" boundary; everything else
//! works in plain `u32` / `u64`.
//!
//! aarch64 Apple Silicon is little-endian, matching the Mach-O file
//! layout, so the LE choice is the ABI, not a portability shim.
//! ELF output does not go through this crate: torajs-link writes
//! the ELF executable directly.

#![deny(unsafe_code)]

mod macho;
mod object;
mod write;

pub use macho::segment::{Section64, SegmentCommand64};
pub use macho::symtab::StringTable;
pub use object::{write_object, write_object_with_names};
