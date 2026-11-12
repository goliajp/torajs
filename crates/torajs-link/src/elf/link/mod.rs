//! Linking a program against an ELF runtime image into a static Linux
//! executable for the instruction set the config's format names: read
//! the members, pull the sections the program reaches, lay the
//! segments out, resolve every relocation against the final addresses,
//! write the file.

mod elide;
mod layout;
mod machine;
mod patch;
mod pool;
mod reach;
mod relax_x86;
mod start;
mod start_x86_64;
mod syms;
mod symtab;
mod user;

use torajs_elf::{PF_R, PF_W, PF_X};
use torajs_rtimage::image::{Image, ImageError};

use crate::elf::read::member_obj::{ElfMachine, ElfMemberError};
use crate::elf::write::image::{ElfImage, ElfImageError, Segment, TlsTemplate, write_elf};
use crate::elf::write::symtab::ElfSym;
use crate::format::{Elf64, ObjectFormat};
use crate::isa_arm64::PageOff12Misaligned;
use crate::isa_relocs::{ForeignReloc, check_relocs};
use crate::link_config::LinkConfig;
use crate::member_record::{MemberObject, RelocKind, SectionKind};
use crate::program_tables::program_table_bytes;
use crate::resolve::SymLookup;
use layout::Seg;
use pool::Pool;
use syms::Syms;

#[derive(Debug)]
pub enum ElfLinkError {
    Image(ImageError),
    Member {
        archive: usize,
        member: String,
        err: ElfMemberError,
    },
    /// A member for an instruction set other than the executable's
    /// `e_machine`.
    ForeignMachine {
        archive: usize,
        member: String,
        machine: ElfMachine,
    },
    /// A user function compiled for an instruction set other than the
    /// executable's.
    ForeignReloc(ForeignReloc),
    /// Names nothing defines, sorted.
    Unresolved(Vec<String>),
    /// A reached section the link does not place (debug info, unwind
    /// tables, an `.init_array`).
    UnsupportedSection {
        member: String,
        section: String,
    },
    SiteOutOfRange {
        site: u32,
        size: usize,
    },
    BranchOutOfRange {
        site: u64,
        target: u64,
    },
    /// A relocation's value does not fit the field it patches.
    RelocOverflow {
        site: u64,
        kind: RelocKind,
        value: i64,
    },
    Misaligned(PageOff12Misaligned),
    /// A thread-local relocation to something outside the block.
    TlsWithoutBlock {
        site: u64,
    },
    Write(ElfImageError),
    /// The elide's judgment failed: a shape that does not match the
    /// code it names, or a probe's closure that does not resolve.
    Elide(String),
}

impl std::fmt::Display for ElfLinkError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ElfLinkError::Unresolved(names) => {
                writeln!(f, "{} undefined symbol(s):", names.len())?;
                for n in names {
                    writeln!(f, "  {n}")?;
                }
                Ok(())
            }
            other => write!(f, "{other:?}"),
        }
    }
}

/// Link `cfg` into the bytes of an `ET_EXEC`, with the shapes the
/// elide proves the program cannot need left out.
pub fn link_elf(mut cfg: LinkConfig<Elf64>) -> Result<Vec<u8>, ElfLinkError> {
    check_relocs(cfg.isa(), &cfg.funcs).map_err(ElfLinkError::ForeignReloc)?;
    let machine = cfg.format.machine;
    let image = Image::parse(&cfg.image).map_err(ElfLinkError::Image)?;
    let pool = Pool::read(&image, machine)?;
    if let Some(assumed) = elide::judge_elide(&cfg, &pool, machine::shape_patcher(machine))? {
        cfg.funcs = assumed.funcs;
        if let Some(layouts) = assumed.class_layouts {
            cfg.class_layouts = layouts;
        }
        if let Some(rows) = assumed.fn_name_globals {
            cfg.fn_name_globals = rows;
        }
    }
    let cfg = &cfg;
    let user = user::UserNames::collect(cfg, &cfg.funcs);
    let live = reach::reach(&cfg.entry, &cfg.funcs, &pool, &user)?;
    let layout = layout::place(cfg, &pool, &live);
    if std::env::var_os("TORAJS_ELF_LINK_DIAG").is_some() {
        dump(&pool, &live, &layout);
    }
    let syms = Syms::new(cfg, &pool, &layout, &live);

    let mut text = vec![0u8; layout.text_len as usize];
    let mut ro = vec![0u8; layout.ro_len as usize];
    let mut rw = vec![0u8; layout.rw_file_len as usize];

    let entry = syms
        .vaddr(&cfg.entry)
        .ok_or_else(|| ElfLinkError::Unresolved(vec![cfg.entry.clone()]))?;
    let start_vaddr = layout.text_vaddr + layout.start_off;
    let start = start::start_bytes(
        machine,
        start::StartAt {
            start: start_vaddr,
            entry,
            tcb: layout.tcb_vaddr,
            auxv: layout.auxv_vaddr,
            ctors: layout.ctors,
        },
    );
    text[layout.start_off as usize..][..start.len()].copy_from_slice(&start);

    let resolved = machine::user_relocs(machine, &cfg.funcs, &layout.fn_vaddrs, &syms);
    for (f, off) in resolved.iter().zip(&layout.fn_offs) {
        if let Some(off) = off {
            text[*off as usize..][..f.bytes.len()].copy_from_slice(&f.bytes);
        }
    }

    write_members(&pool, &live, &layout, &syms, [&mut text, &mut ro, &mut rw])?;
    // the static executable sits at its link address, so each pointer
    // slot holds its target's address and nothing tells a loader about it
    let base = Elf64::IMAGE_BASE;
    let slots = (layout.tables.pointer_slots(&layout.fn_vaddrs, base))
        .map(|s| -> Vec<u64> { s.into_iter().map(|(_, off)| base + off).collect() });
    let tables = program_table_bytes(
        cfg,
        &layout.tables,
        &layout.fn_vaddrs,
        slots.each_ref().map(Vec::as_slice),
    );
    ro[layout.tables_off as usize..][..tables.len()].copy_from_slice(&tables);
    for (key, i) in &layout.got {
        let v = syms
            .key(key.0)
            .ok_or_else(|| ElfLinkError::Unresolved(vec![format!("{:?}", key.0)]))?
            .wrapping_add(key.1 as u64);
        ro[(layout.got_off + i * 8) as usize..][..8].copy_from_slice(&v.to_le_bytes());
    }
    let symbols = if cfg.strip_member_symbols {
        Vec::new()
    } else {
        symtab::rows(cfg, &pool, &live, &layout)?
    };
    let image = elf_image(machine, &layout, start_vaddr, [text, ro, rw], symbols);
    write_elf(&image).map_err(ElfLinkError::Write)
}

/// Every live member section's bytes, patched, into its segment's,
/// `segs` in `.text`, `.rodata`, `.data` order.
fn write_members(
    pool: &Pool<'_>,
    live: &reach::Live<'_>,
    layout: &layout::Layout<'_>,
    syms: &Syms<'_, '_>,
    segs: [&mut Vec<u8>; 3],
) -> Result<(), ElfLinkError> {
    let [text, ro, rw] = segs;
    for &(m, o) in &live.sections {
        let placed = layout.sections[&(m, o)];
        let section = pool.section(m, o).expect("live sections exist");
        debug_assert_ne!(section.kind, SectionKind::NonAlloc);
        if !section.has_file_bytes {
            continue;
        }
        let member = &pool.members[m as usize];
        let bad = |err| pool.member_error(m, err);
        let payload = member.obj.payload(o).map_err(bad)?;
        let relocs = member.obj.reloc_records(o).map_err(bad)?;
        let into = match placed.seg {
            Seg::Text => &mut *text,
            Seg::Ro => &mut *ro,
            Seg::Rw => &mut *rw,
        };
        let bytes = &mut into[placed.off as usize..][..payload.len()];
        bytes.copy_from_slice(payload);
        let mut resolve = |r: &_| syms.target(m, r);
        patch::apply(
            bytes,
            layout.vaddr(placed),
            &relocs,
            layout.tls.as_ref(),
            &mut resolve,
        )?;
    }
    Ok(())
}

/// The executable image of the three segments' `bytes`.
fn elf_image(
    machine: ElfMachine,
    layout: &layout::Layout<'_>,
    entry: u64,
    bytes: [Vec<u8>; 3],
    symbols: Vec<ElfSym>,
) -> ElfImage {
    let [text, ro, rw] = bytes;
    ElfImage {
        machine: machine.e_machine(),
        entry,
        segments: vec![
            Segment {
                name: ".text",
                vaddr: layout.text_vaddr,
                bytes: text,
                memsz: layout.text_len,
                flags: PF_R | PF_X,
            },
            Segment {
                name: ".rodata",
                vaddr: layout.ro_vaddr,
                bytes: ro,
                memsz: layout.ro_len,
                flags: PF_R,
            },
            Segment {
                name: ".data",
                vaddr: layout.rw_vaddr,
                bytes: rw,
                memsz: layout.rw_memsz,
                flags: PF_R | PF_W,
            },
        ],
        tls: layout.tls.map(|t| TlsTemplate {
            vaddr: t.tmpl_vaddr,
            filesz: t.filesz,
            memsz: t.memsz,
            align: t.align,
        }),
        symbols,
    }
}

/// `TORAJS_ELF_LINK_DIAG=1`: every placed section, user function and
/// link-defined symbol with its address, to stderr.
fn dump(pool: &Pool<'_>, live: &reach::Live<'_>, layout: &layout::Layout<'_>) {
    for &(m, o) in &live.sections {
        let s = pool.section(m, o).expect("live sections exist");
        eprintln!(
            "{:#x} {:>8} {:?} {} {}",
            layout.section_vaddr(m, o).unwrap_or(0),
            s.size,
            s.kind,
            pool.member_name(m),
            String::from_utf8_lossy(s.name)
        );
    }
    for (name, v) in &layout.syms {
        eprintln!("{v:#x} sym {name}");
    }
    for (i, v) in layout.fn_vaddrs.iter().enumerate() {
        if *v != 0 {
            eprintln!("{v:#x} fn #{i}");
        }
    }
    eprintln!(
        "text {:#x}+{:#x} ro {:#x}+{:#x} rw {:#x}+{:#x}/{:#x} tcb {:#x} tls {:?}",
        layout.text_vaddr,
        layout.text_len,
        layout.ro_vaddr,
        layout.ro_len,
        layout.rw_vaddr,
        layout.rw_file_len,
        layout.rw_memsz,
        layout.tcb_vaddr,
        layout.tls
    );
}
