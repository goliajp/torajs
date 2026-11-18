//! In-process loader for the prelinked runtime image
//! ([`torajs_link::rtlinked_format`]). `tr run` reserves the image's
//! span and a program window below it ([`image::reserve`]), links the
//! program for that window ([`torajs_link::rtlinked_program`]), places
//! both ([`image::map_image`], [`program::map_program`]), binds the
//! image's per-program slots and thread-local variables, and calls the
//! program's entry ([`enter::enter`]) instead of writing and starting
//! a new executable.
//!
//! Only an arm64 macOS process loads the image; on any other target
//! the crate is empty.

#![cfg(all(target_arch = "aarch64", target_vendor = "apple"))]

pub mod enter;
pub mod image;
mod lazy;
pub mod libsystem;
pub mod program;
mod sys;
pub mod tlv;

use torajs_link::format::{MachO, ObjectFormat};
use torajs_link::rtlinked_format::{FormatError, ImportKind, RtLinkedImage};

pub use image::Placement;

#[derive(Debug)]
pub enum LoadError {
    /// A system call failed.
    Os(&'static str, std::io::Error),
    /// Memory or a file did not come out where the loader needs it.
    Misplaced(&'static str),
    Image(FormatError),
    /// The program stream is not one the loader can place.
    Program(&'static str),
    /// The program spans this many bytes, more than the window holds.
    TooLarge(u64),
    Tlv(tlv::BindError),
    /// The image does not export a name the loader calls.
    MissingExport(&'static str),
    /// libSystem lacks a symbol the image imports.
    MissingImport(&'static str),
}

/// Where a program table the image reads is absent: a zero count, and
/// an empty table behind it.
static ZERO: [u64; 2] = [0; 2];

/// Fill the image's program-table slots: `tables` pairs each table
/// name with where the program link put it (`None`: the program has
/// none), in the program's own vaddrs.
///
/// # Safety
///
/// The image is mapped at `at` ([`image::map_image`]).
pub unsafe fn bind_user_tables(
    img: &RtLinkedImage<'_>,
    at: &Placement,
    tables: &[(&str, Option<u64>)],
) -> Result<(), LoadError> {
    for imp in img.imports().map_err(LoadError::Image)? {
        if imp.kind != ImportKind::UserTable {
            continue;
        }
        let addr = match tables.iter().find(|(n, _)| *n == imp.name) {
            Some((_, Some(v))) => at.program_at + (v - MachO::IMAGE_BASE),
            _ => ZERO.as_ptr() as u64,
        };
        // SAFETY: `imports` passed the slot through `check_slot`, so it is an 8-byte word
        // of the data region, which `map_image` mapped writable at `at.image_at`
        unsafe { ((at.image_at + u64::from(imp.slot_off)) as *mut u64).write(addr) };
    }
    Ok(())
}

/// Bind every TLV descriptor of the mapped image to the loader's
/// thunk ([`tlv::bind`]); the initial block contents come from the
/// mapped (and slid) data.
///
/// # Safety
///
/// The image is mapped at `at` and stays mapped for the process.
pub unsafe fn bind_tlv(img: &RtLinkedImage<'_>, at: &Placement) -> Result<(), LoadError> {
    if img.header.tlv.count == 0 {
        return Ok(());
    }
    let t = img.header.tlv_template;
    let init_ptr = (at.image_at + u64::from(t.file_off)) as *const u8;
    // SAFETY: `parse` checked the tlv template's file bytes lie inside the data region,
    // which stays mapped at `at` for the rest of the process
    let init = unsafe { std::slice::from_raw_parts(init_ptr, t.file_size as usize) };
    let binding = tlv::bind(tlv::TlvTemplate {
        init,
        init_at: (t.file_off - t.vm_off) as usize,
        block_len: t.vm_size as usize,
    })
    .map_err(LoadError::Tlv)?;
    for d in img.tlv_descriptors() {
        let desc = (at.image_at + u64::from(d)) as *mut tlv::TlvDescriptor;
        // SAFETY: `parse` checked each descriptor is a 24-byte, 8-aligned run of the
        // file-backed data region, mapped writable at `at` and not yet run
        unsafe {
            (*desc).thunk = binding.thunk;
            (*desc).key = binding.key;
        }
    }
    Ok(())
}

/// The placed address of image export `name`.
pub fn image_export(
    img: &RtLinkedImage<'_>,
    at: &Placement,
    name: &'static str,
) -> Result<u64, LoadError> {
    let off = img.export(name).map_err(LoadError::Image)?;
    let off = off.ok_or(LoadError::MissingExport(name))?;
    Ok(at.image_at + u64::from(off))
}

#[cfg(feature = "trap-note")]
mod trap_note;

/// Record where `tr run` reserved the program window (`program_at` up
/// to the image) and the image (`image_len` bytes from `image_at`), for
/// the SIGTRAP / SIGILL handler the `trap-note` feature installs;
/// without that feature this does nothing.
pub fn note_placement(program_at: u64, image_at: u64, image_len: u64) {
    #[cfg(feature = "trap-note")]
    trap_note::note_placement(program_at, image_at, image_len);
    #[cfg(not(feature = "trap-note"))]
    let _ = (program_at, image_at, image_len);
}
