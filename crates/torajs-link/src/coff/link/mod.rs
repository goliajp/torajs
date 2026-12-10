//! Linking COFF objects and `.lib` archives into an x64 PE32+ image:
//! read every input once ([`pool`]), take the closure of the entry
//! over the relocations ([`reach`]), place the live sections into
//! image sections ([`place`]), fix their addresses with
//! [`PeLayout`], and patch their bytes ([`patch`]).
//!
//! Only what the entry reaches is paid for: an unreached member's
//! sections are never copied or patched, an import gets a table entry
//! only when referenced and a stub only when called by its bare name,
//! and of the members the link synthesizes ([`crate::coff::crt`]) only
//! those a reference reaches are linked.
//!
//! Only a `tr` carrying a PE target's runtime image calls this module,
//! so no other `tr` links it.

mod check;
mod patch;
mod place;
mod pool;
mod pool_rows;
mod reach;
mod resolve;

#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_config;
#[cfg(test)]
mod tests_crt;
#[cfg(test)]
mod tests_image;
#[cfg(test)]
mod tests_input;
#[cfg(test)]
mod tests_keep;
#[cfg(test)]
mod tests_program;
#[cfg(test)]
mod tests_shim;

use torajs_rtimage::image::ImageError;

use crate::coff::crt;
use crate::coff::read::archive::CoffArError;
use crate::coff::read::import::CoffImportError;
use crate::coff::read::object::CoffMemberError;
use crate::coff::write::image::write_pe;
use crate::coff::write::layout::{PeImageError, PeLayout};
use crate::coff::write::program::{
    ObjectDefinition, write_program_object, write_program_object_with_defs,
};
use crate::format::Pe;
use crate::isa_relocs::{ForeignReloc, check_relocs};
use crate::link_config::LinkConfig;
use crate::link_defs;
use crate::member_record::RelocKind;
use patch::{Addrs, section_bytes};
use resolve::Loc;

/// What a link reads.
#[derive(Debug, Clone)]
pub struct PeLinkInput<'a> {
    /// Objects every one of which is loaded, each with a name for
    /// errors.
    pub objects: Vec<(&'a str, &'a [u8])>,
    /// Archives searched in order for what the objects leave undefined.
    pub libs: PeLibs<'a>,
    /// The symbol the image starts at, or with `crt_start` the
    /// function the start code calls.
    pub entry: &'a str,
    /// Whether the image starts at the synthesized start code, which
    /// calls `entry` as `main(argc, argv, envp)` and exits with what it
    /// returns.
    pub crt_start: bool,
}

/// The archives a link searches, in search order.
#[derive(Debug, Clone)]
pub enum PeLibs<'a> {
    /// `.lib` files as written.
    Archives(Vec<&'a [u8]>),
    /// The runtime image of `.lib` files ([`build_pe_image`]): the same
    /// members in the same order, without the linker members a link
    /// does not read.
    ///
    /// [`build_pe_image`]: crate::coff::read::image::build_pe_image
    Image(&'a [u8]),
}

#[derive(Debug)]
pub enum PeLinkError {
    /// A user function compiled for an instruction set other than x64.
    ForeignReloc(ForeignReloc),
    /// Input `input` (objects first, then archives) is no `.lib`.
    Archive {
        input: usize,
        err: CoffArError,
    },
    /// The runtime image does not parse.
    Image(ImageError),
    /// A member of the runtime image's archive `input` (counted as in
    /// [`PeLinkError::Archive`]) has the import signatures but does not
    /// decode as a short import.
    Import {
        input: usize,
        member: String,
        err: CoffImportError,
    },
    Member {
        input: usize,
        member: String,
        err: CoffMemberError,
    },
    /// Names nothing defines, sorted.
    Unresolved(Vec<String>),
    /// A reached section the image cannot map (debug info).
    UnsupportedSection {
        member: String,
        section: String,
    },
    /// An import by ordinal, which the import table does not write.
    OrdinalImport {
        symbol: String,
    },
    /// A COMDAT copy its `IMAGE_COMDAT_SELECT_*` rule refuses next to
    /// the copy kept.
    DuplicateComdat {
        symbol: String,
        selection: u8,
    },
    /// A relocation's value does not fit its field.
    RelocOverflow {
        site: u64,
        kind: RelocKind,
        value: i64,
    },
    SiteOutOfRange {
        site: u32,
        size: usize,
    },
    /// Two loaded members define `symbol`, at least one of them
    /// outside a COMDAT: `first` is the definition the link took.
    DuplicateSymbol {
        symbol: String,
        first: String,
        second: String,
    },
    /// A weak external whose chain of defaults comes back to itself.
    WeakCycle {
        symbol: String,
    },
    /// A `SECREL` / `SECTION` relocation to an absolute symbol.
    NoSection {
        site: u64,
    },
    /// The entry is not code.
    BadEntry,
    /// `__xl_a`, which opens the TLS callback list, is not in `.rdata`.
    TlsCallbacks,
    /// A section passes 4 GiB.
    TooLarge,
    Layout(PeImageError),
}

/// A linked image before its headers are written: the layout fixing
/// every address, each image section's bytes, the RVAs of the 64-bit
/// addresses in them, and the entry.
#[derive(Debug)]
pub struct PeLinked {
    pub layout: PeLayout,
    pub sections: Vec<Vec<u8>>,
    pub base_relocs: Vec<u32>,
    pub entry_va: u64,
}

impl PeLinked {
    /// The executable's bytes.
    pub fn write(&self) -> Result<Vec<u8>, PeImageError> {
        let bytes: Vec<&[u8]> = self.sections.iter().map(Vec::as_slice).collect();
        write_pe(&self.layout, &bytes, &self.base_relocs, self.entry_va)
    }
}

/// Link `input` into an image entered at `input.entry`.
pub fn link_pe(input: &PeLinkInput<'_>) -> Result<PeLinked, PeLinkError> {
    link_pe_with_defs(input, None)
}

fn link_pe_with_defs(
    input: &PeLinkInput<'_>,
    definitions: Option<(&LinkConfig<Pe>, Vec<ObjectDefinition>)>,
) -> Result<PeLinked, PeLinkError> {
    let crt = crt::members(input.entry);
    let crt: Vec<(&str, &[u8])> = crt.iter().map(|(n, b)| (*n, b.as_slice())).collect();
    let pool = pool::Pool::read(input, &crt)?;
    let start = if input.crt_start {
        crt::START
    } else {
        input.entry
    };
    let live = reach::reach(&pool, start)?;
    let placed = place::place(&pool, &live)?;
    let layout = PeLayout::new(placed.shape.clone()).map_err(PeLinkError::Layout)?;
    let addrs = Addrs::new(&placed, &layout, &live);
    let (sections, base_relocs) = section_bytes(&pool, &live, &addrs)?;
    let entry = pool
        .by_name(start.as_bytes(), None)
        .ok()
        .flatten()
        .expect("reach resolved the entry");
    let entry_va = match entry {
        Loc::Section { .. } | Loc::Stub(_) => addrs.of(entry)?.va,
        _ => return Err(PeLinkError::BadEntry),
    };
    if let Some((cfg, definitions)) = definitions {
        link_defs::print(
            cfg,
            definitions.into_iter().filter_map(|def| {
                let &(out, offset) = placed.at.get(&(0, def.section))?;
                Some(def.place(layout.section_va(out)? + offset))
            }),
        );
    }
    Ok(PeLinked {
        layout,
        sections,
        base_relocs,
        entry_va,
    })
}

/// Link `cfg`'s program, written as one object, against its runtime
/// image into the bytes of an image entered at the start code, which
/// calls `cfg.entry` as `main`.
///
/// The elide's sites and stubs are not read: every site keeps the call
/// it was compiled with, to the runtime's own definition. The image
/// carries no symbol table and no signature, so `strip_member_symbols`
/// and `codesign_ident` have nothing to act on, and the link takes only
/// what the start code reaches whether `dead_strip` is set or not.
#[inline]
pub fn link_pe_config(cfg: &LinkConfig<Pe>) -> Result<Vec<u8>, PeLinkError> {
    check_relocs(cfg.isa(), &cfg.funcs).map_err(PeLinkError::ForeignReloc)?;
    let mut definitions = crate::link_map::wanted().then(Vec::new);
    let program = match &mut definitions {
        Some(definitions) => write_program_object_with_defs(cfg, Some(definitions)),
        None => write_program_object(cfg),
    };
    let input = PeLinkInput {
        objects: vec![("program", &program)],
        libs: PeLibs::Image(&cfg.image),
        entry: cfg.entry.spelled(),
        crt_start: true,
    };
    link_pe_with_defs(&input, definitions.map(|records| (cfg, records)))?
        .write()
        .map_err(PeLinkError::Layout)
}
