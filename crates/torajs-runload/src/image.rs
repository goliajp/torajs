//! Placing the prelinked image: one reservation holds the program
//! window and, right above it, the image. The image text is mapped
//! from the executable file itself (the pages tr's signature already
//! covers), the data region is copied from its template, slid when the
//! reservation did not land at the preferred base, and the import
//! slots are filled.

use std::ffi::c_void;

use torajs_link::rtlinked_format::{ImportKind, RtLinkedImage, SEGMENT_ALIGN};

use crate::{LoadError, lazy, libsystem, sys};

/// Bytes below the image the program may occupy. Program code reaches
/// the image with `bl` (±128 MiB), so the window plus the image text
/// stays inside that.
pub const PROGRAM_WINDOW: u64 = 64 << 20;

/// Where one run's program and image go.
#[derive(Debug, Clone, Copy)]
pub struct Placement {
    /// The program's first byte (its Mach-O header).
    pub program_at: u64,
    /// The image origin.
    pub image_at: u64,
}

fn os_err(what: &'static str) -> LoadError {
    LoadError::Os(what, std::io::Error::last_os_error())
}

/// Reserve the program window and the image's span, at the preferred
/// base when the kernel grants it.
pub fn reserve(img: &RtLinkedImage<'_>) -> Result<Placement, LoadError> {
    let image_len = u64::from(img.header.vm_size).next_multiple_of(SEGMENT_ALIGN.into());
    let hint = img.header.preferred_base - PROGRAM_WINDOW;
    let len = (PROGRAM_WINDOW + image_len) as usize;
    let flags = sys::MAP_PRIVATE | sys::MAP_ANON;
    // SAFETY: no MAP_FIXED: the address is only a hint, so the kernel picks free
    // address space and no existing mapping is touched
    let p = unsafe { sys::mmap(hint as *mut c_void, len, sys::PROT_NONE, flags, -1, 0) };
    if sys::failed(p) {
        return Err(os_err("reserve"));
    }
    let program_at = p as u64;
    if !program_at.is_multiple_of(SEGMENT_ALIGN.into()) {
        return Err(LoadError::Misplaced("reservation"));
    }
    Ok(Placement {
        program_at,
        image_at: program_at + PROGRAM_WINDOW,
    })
}

/// The file offset of `bytes` in the running executable. The main
/// image's `__TEXT` starts at file offset 0 at the mach header, so the
/// offset is the distance from it while `bytes` lies in `__TEXT`.
fn executable_file_off(bytes: &[u8]) -> Result<i64, LoadError> {
    let header = &raw const sys::MH_EXECUTE_HEADER;
    // SAFETY: `_mh_execute_header` is this process's own mach header, mapped for the
    // process's whole life
    let text_size = unsafe { main_text_vmsize(header) };
    let off = (bytes.as_ptr() as u64).wrapping_sub(header as u64);
    if off + bytes.len() as u64 > text_size {
        return Err(LoadError::Misplaced(
            "image text outside the executable's __TEXT",
        ));
    }
    Ok(off as i64)
}

/// `vmsize` of the `__TEXT` segment in the mach header at `header`.
pub(crate) unsafe fn main_text_vmsize(header: *const u8) -> u64 {
    // SAFETY: the header and the load commands after it lie in the executable's mapped
    // `__TEXT`; dyld walked the same `ncmds` commands, each `cmdsize` long, to
    // load this process, so every read below stays inside them
    let rd32 = |p: *const u8| unsafe { p.cast::<u32>().read_unaligned() };
    let ncmds = rd32(unsafe { header.add(16) });
    let mut lc = unsafe { header.add(32) };
    for _ in 0..ncmds {
        let cmd = rd32(lc);
        let segname = unsafe { std::slice::from_raw_parts(lc.add(8), 16) };
        if cmd == torajs_macho::segment::LC_SEGMENT_64 && segname.starts_with(b"__TEXT\0") {
            return unsafe { lc.add(32).cast::<u64>().read_unaligned() };
        }
        lc = unsafe { lc.add(rd32(lc.add(4)) as usize) };
    }
    0
}

fn executable_fd() -> Result<i32, LoadError> {
    let mut buf = [0u8; 4096];
    let mut size = buf.len() as u32;
    // SAFETY: `buf` is writable for `size` bytes, as the call requires
    if unsafe { sys::_NSGetExecutablePath(buf.as_mut_ptr().cast(), &mut size) } != 0 {
        return Err(LoadError::Misplaced("executable path"));
    }
    // SAFETY: the call above succeeded, so `buf` holds a NUL-terminated path
    let fd = unsafe { sys::open(buf.as_ptr().cast(), sys::O_RDONLY) };
    if fd < 0 {
        return Err(os_err("open executable"));
    }
    Ok(fd)
}

/// Map the image text from the executable and the data from its
/// template, slide it, and fill every import slot but the program's
/// tables, each libSystem one with the address libSystem gives its
/// name.
///
/// # Safety
///
/// `at` came from [`reserve`] for `img`, and `img` is the image tr
/// embeds (its text lies in tr's file).
pub unsafe fn map_image(img: &RtLinkedImage<'static>, at: &Placement) -> Result<(), LoadError> {
    let h = &img.header;
    let base = at.image_at;
    let file_off = executable_file_off(img.text())?;
    let fd = executable_fd()?;
    let text_at = (base + u64::from(h.text.vm_off)) as *mut c_void;
    let prot = sys::PROT_READ | sys::PROT_EXEC;
    let flags = sys::MAP_PRIVATE | sys::MAP_FIXED;
    let len = h.text.vm_size as usize;
    // SAFETY: `parse` keeps the text region inside the image span, which `reserve`
    // mapped for this image at `at`, so MAP_FIXED replaces only that
    let p = unsafe { sys::mmap(text_at, len, prot, flags, fd, file_off) };
    // SAFETY: `fd` came from `executable_fd` above and nothing else holds it
    unsafe { sys::close(fd) };
    if sys::failed(p) {
        return Err(os_err("map image text"));
    }

    let data_at = (base + u64::from(h.data.vm_off)) as *mut c_void;
    let prot = sys::PROT_READ | sys::PROT_WRITE;
    let flags = sys::MAP_PRIVATE | sys::MAP_FIXED | sys::MAP_ANON;
    // SAFETY: the data region, like the text, lies inside the span `reserve` mapped
    let p = unsafe { sys::mmap(data_at, h.data.vm_size as usize, prot, flags, -1, 0) };
    if sys::failed(p) {
        return Err(os_err("map image data"));
    }
    let template = img.data_template();
    // SAFETY: the template is the data's `file_size` bytes, which `parse` keeps within
    // `vm_size`, the writable mapping just made; the source is tr's own file
    unsafe { std::ptr::copy_nonoverlapping(template.as_ptr(), data_at.cast(), template.len()) };

    let slide = base.wrapping_sub(h.preferred_base);
    if slide != 0 {
        for off in img.rebases() {
            let slot = (base + u64::from(off)) as *mut u64;
            // SAFETY: `parse` checked every rebase is an 8-byte word of the file-backed data,
            // mapped writable above
            unsafe { slot.write(slot.read().wrapping_add(slide)) };
        }
    }

    let mut lazy_count = 0;
    for imp in img.imports().map_err(LoadError::Image)? {
        let slot = (base + u64::from(imp.slot_off)) as *mut usize;
        match imp.kind {
            ImportKind::LibSystem => {
                let addr =
                    libsystem::lookup_import(imp.name).ok_or(LoadError::MissingImport(imp.name))?;
                // SAFETY: `imports` passed every slot through `check_slot` (an 8-byte word
                // of the data region, mapped writable above, never unmapped)
                unsafe { slot.write(addr as usize) }
            }
            ImportKind::LazyDylib => {
                if lazy_count == lazy::MAX_LAZY {
                    return Err(LoadError::Misplaced("more lazy imports than trampolines"));
                }
                // SAFETY: the same checked slot, which lives as long as the
                // process, and `lazy_count` is below `MAX_LAZY`
                unsafe { lazy::bind(lazy_count, slot, imp.name) };
                lazy_count += 1;
            }
            ImportKind::UserTable => {}
        }
    }
    Ok(())
}
