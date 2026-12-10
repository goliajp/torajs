//! Link a program for a process that already holds the prelinked
//! runtime image ([`crate::rtlinked_format`]) in memory. The result is
//! an ordinary `MH_EXECUTE` byte stream with no runtime member in it:
//! every name the program reaches in the runtime resolves to the
//! image's export, at the address the image will have once the loader
//! places the program's `IMAGE_BASE` at `program_at`. The loader maps
//! the stream's segments there unchanged and applies its chained fixups
//! as dyld would.

use crate::symbol::lt::{CallTarget, RelocKind};

use crate::archive_link::ArchiveLayoutError;
use crate::format::{MachO, ObjectFormat};
use crate::link_config::LinkConfig;
use crate::macho::write::archive_emit::link_to_exec_with_addrs;
use crate::rtlinked_build::USER_TABLE_NAMES;
use crate::rtlinked_format::{FormatError, RtLinkedImage};

#[derive(Debug)]
pub enum ProgramLinkError {
    Layout(ArchiveLayoutError),
    Image(FormatError),
    /// A program function or global carries the name of an image
    /// export: the image's own references are bound already, so the
    /// program's copy would shadow only some of them.
    Shadows(String),
    /// An image export lies too far below the program for the link's
    /// vaddr space.
    OutOfRange(String),
    /// The program would start at this address, below `IMAGE_BASE`,
    /// which the link's vaddrs cannot shift down to.
    BelowImageBase(u64),
}

/// The linked program, in its own vaddrs (`IMAGE_BASE` = its first
/// byte), and where it defines each of [`USER_TABLE_NAMES`].
#[derive(Debug)]
pub struct ProgramLink {
    pub macho: Vec<u8>,
    pub user_tables: Vec<Option<u64>>,
}

fn target_name(kind: &RelocKind) -> Option<&str> {
    match kind {
        RelocKind::CallSite {
            target: CallTarget::Extern(n),
        } => Some(n.spelled()),
        RelocKind::CallSite { .. } => None,
        RelocKind::Page21 { target_sym }
        | RelocKind::PageOff12 { target_sym }
        | RelocKind::Pc32 { target_sym }
        | RelocKind::AbsPtr64 { target_sym } => Some(target_sym.spelled()),
    }
}

/// The names the program link defines, but for the tables the image
/// reads through its slots ([`USER_TABLE_NAMES`]).
fn program_defined<F>(cfg: &LinkConfig<F>) -> impl Iterator<Item = &str> {
    let funcs = cfg.funcs.iter().filter(|f| !f.bytes.is_empty());
    funcs
        .map(|f| f.name.spelled())
        .chain(cfg.strings.iter().map(|e| e.sym.spelled()))
        .chain(cfg.data_globals.iter().map(|e| e.sym.spelled()))
        .chain(cfg.vtable_globals.iter().map(|e| e.sym.spelled()))
        .filter(|n| !USER_TABLE_NAMES.contains(n))
}

/// Link `cfg` against `img`, whose origin sits at `image_at`, for a
/// program placed at `program_at`. Only the names the program's relocs
/// reach are looked up in the export table. The link inputs that work
/// by rewriting or shadowing runtime members (dead-strip, its elidable
/// sites and guarded stubs) are dropped: the image's members are
/// linked already.
pub fn link_program_for_image(
    mut cfg: LinkConfig<MachO>,
    img: &RtLinkedImage<'_>,
    image_at: u64,
    program_at: u64,
) -> Result<ProgramLink, ProgramLinkError> {
    let shift = program_at
        .checked_sub(MachO::IMAGE_BASE)
        .ok_or(ProgramLinkError::BelowImageBase(program_at))?;
    for name in program_defined(&cfg) {
        if img.export(name).map_err(ProgramLinkError::Image)?.is_some() {
            return Err(ProgramLinkError::Shadows(name.to_string()));
        }
    }
    let mut sym_table = std::mem::take(&mut cfg.sym_table);
    for f in &cfg.funcs {
        for r in &f.relocs {
            let Some(name) = target_name(&r.kind) else {
                continue;
            };
            if crate::resolve::SymLookup::image_vaddr(
                &sym_table,
                crate::symbol::ImageName::read(name),
            )
            .is_some()
            {
                continue;
            }
            if let Some(off) = img.export(name).map_err(ProgramLinkError::Image)? {
                let at = (image_at + u64::from(off))
                    .checked_sub(shift)
                    .ok_or_else(|| ProgramLinkError::OutOfRange(name.to_string()))?;
                sym_table.define(
                    crate::resolve::Defined::Member(crate::symbol::ImageName::read(name)),
                    at,
                );
            }
        }
    }
    cfg.sym_table = sym_table;
    cfg.dead_strip = false;
    cfg.guarded_stubs.clear();
    cfg.elidable_sites.clear();
    cfg.image = torajs_rtimage::image::build(&[])
        .expect("an image of no archives")
        .into();
    let (macho, user_tables) =
        link_to_exec_with_addrs(cfg, &USER_TABLE_NAMES).map_err(ProgramLinkError::Layout)?;
    Ok(ProgramLink { macho, user_tables })
}
