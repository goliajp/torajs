//! Where each live section lands: one image section per kind of
//! content, in the order `.text`, `.rdata`, `.data`, `.pdata`, `.tls`,
//! `.bss`. Inside one, the inputs are grouped by the name before `$`,
//! groups in the order their first input appears, inputs sorted by
//! full name (so `.CRT$XCA` .. `.CRT$XCZ` and `.tls` .. `.tls$ZZZ` keep
//! their brackets), members in input order. The import stubs follow
//! the code, the common symbols the zero-filled data; a thread-local
//! with no initial value goes after every one that has one, since
//! the template's zero fill is its tail. The `.CRT` lists go to
//! `.rdata` whatever their flags, so each list's brackets share one
//! section; the TLS directory's callback array starts 8 bytes past
//! `__xl_a`, the null opening the list, so a null an input puts in
//! `.CRT$XLA` ahead of it does not end the list early.

use std::collections::HashMap;

use torajs_pe::{
    IMAGE_SCN_CNT_CODE, IMAGE_SCN_CNT_INITIALIZED_DATA, IMAGE_SCN_CNT_UNINITIALIZED_DATA,
    IMAGE_SCN_MEM_EXECUTE, IMAGE_SCN_MEM_READ, IMAGE_SCN_MEM_WRITE,
};

use super::PeLinkError;
use super::pool::Pool;
use super::reach::Live;
use super::resolve::Loc;
use crate::coff::crt::TLS_CALLBACKS_START;
use crate::coff::read::group::{group_sections, section_group};
use crate::coff::read::import::ImportBy;
use crate::coff::write::layout::{PeImport, PeShape, SectionShape, TlsShape};
use crate::member_record::SectionKind;

/// One stub: `jmp *slot(%rip)`.
pub(super) const STUB_SIZE: u64 = crate::isa_x86_64::STUB_SIZE;

const CODE: u32 = IMAGE_SCN_CNT_CODE | IMAGE_SCN_MEM_EXECUTE | IMAGE_SCN_MEM_READ;
const RDATA: u32 = IMAGE_SCN_CNT_INITIALIZED_DATA | IMAGE_SCN_MEM_READ;
const DATA: u32 = RDATA | IMAGE_SCN_MEM_WRITE;
const BSS: u32 = IMAGE_SCN_CNT_UNINITIALIZED_DATA | IMAGE_SCN_MEM_READ | IMAGE_SCN_MEM_WRITE;

/// The image sections, in image order.
const OUT: [(&str, u32); 6] = [
    (".text", CODE),
    (".rdata", RDATA),
    (".data", DATA),
    (".pdata", RDATA),
    (".tls", DATA),
    (".bss", BSS),
];
const TEXT: usize = 0;
const RDATA_AT: usize = 1;
const PDATA: usize = 3;
const TLS: usize = 4;
const BSS_AT: usize = 5;

/// Which of [`OUT`] an input section of `kind` named `name` goes to.
fn out_of(name: &[u8], kind: SectionKind) -> usize {
    match kind {
        SectionKind::Text => TEXT,
        SectionKind::ReadOnly if section_group(name).0 == b".pdata" => PDATA,
        _ if section_group(name).0 == b".CRT" => RDATA_AT,
        SectionKind::ReadOnly => RDATA_AT,
        SectionKind::Data => 2,
        SectionKind::TlsData | SectionKind::TlsBss => TLS,
        SectionKind::Bss => BSS_AT,
        // the COFF reader gives no other kind to a section reach takes
        _ => unreachable!("{kind:?} is not a mapped COFF section"),
    }
}

/// Where everything lands, before any address is known.
pub(super) struct Placed<'a> {
    pub(super) shape: PeShape,
    /// Each live section's image section and offset in it.
    pub(super) at: HashMap<(u32, u32), (usize, u64)>,
    pub(super) commons: HashMap<&'a [u8], (usize, u64)>,
    /// The `.text` image section and the offset of the first stub.
    pub(super) stubs: (usize, u64),
    /// Each import's DLL and function position in `shape.imports`.
    pub(super) import_at: HashMap<u32, (usize, usize)>,
    /// The image section holding the `.pdata` entries.
    pub(super) pdata: Option<usize>,
}

/// One image section's inputs being laid out.
#[derive(Default)]
struct Fill {
    at: Vec<((u32, u32), u64)>,
    size: u64,
    file: u64,
    align: u64,
}

impl Fill {
    fn put(&mut self, align: u64, len: u64, has_bytes: bool) -> u64 {
        let off = self.size.next_multiple_of(align);
        self.size = off + len;
        if has_bytes {
            self.file = self.size;
        }
        self.align = self.align.max(align);
        off
    }
}

/// Live sections, each keyed by member and ordinal, with their names.
type Inputs<'n> = Vec<((u32, u32), &'n [u8])>;

/// Every live section's offset in its image section.
fn fill_sections(pool: &Pool<'_>, live: &Live<'_>) -> [Fill; 6] {
    let mut by_out: [Inputs<'_>; 6] = Default::default();
    let mut sorted = live.sections.clone();
    sorted.sort_unstable();
    // zero-filled thread-locals after every initialised one
    sorted.sort_by_key(|&(m, o)| pool.section(m, o).map(|s| s.kind) == Some(SectionKind::TlsBss));
    for (m, o) in sorted {
        let s = pool.section(m, o).expect("live sections exist");
        by_out[out_of(s.name, s.kind)].push(((m, o), s.name));
    }
    let mut fills: [Fill; 6] = Default::default();
    for (fill, inputs) in fills.iter_mut().zip(&by_out) {
        for group in group_sections(inputs) {
            for (m, o) in group.members {
                let s = pool.section(m, o).expect("live sections exist");
                let off = fill.put(1 << s.align_log2, s.size, s.has_file_bytes);
                fill.at.push(((m, o), off));
            }
        }
    }
    fills
}

/// The image sections with inputs, and each of [`OUT`]'s index among
/// them.
fn sections(fills: &[Fill; 6]) -> Result<(Vec<SectionShape>, [Option<usize>; 6]), PeLinkError> {
    let mut out = Vec::new();
    let mut index = [None; 6];
    for (k, fill) in fills.iter().enumerate() {
        if fill.size == 0 {
            continue;
        }
        let too_large = |_| PeLinkError::TooLarge;
        let (name, characteristics) = OUT[k];
        index[k] = Some(out.len());
        out.push(SectionShape {
            name,
            file_size: u32::try_from(fill.file).map_err(too_large)?,
            virtual_size: u32::try_from(fill.size).map_err(too_large)?,
            characteristics,
        });
    }
    Ok((out, index))
}

pub(super) fn place<'a>(pool: &Pool<'a>, live: &Live<'a>) -> Result<Placed<'a>, PeLinkError> {
    let mut fills = fill_sections(pool, live);
    let stubs_off = match live.stubs.len() as u64 {
        0 => fills[TEXT].size,
        n => fills[TEXT].put(8, STUB_SIZE * n, true),
    };
    let mut common_offs = Vec::new();
    for &name in &live.commons {
        let (size, align) = pool.commons[name];
        common_offs.push((name, fills[BSS_AT].put(align, size, false)));
    }
    let (imports, import_at) = imports(pool, live)?;
    let (sections, index) = sections(&fills)?;
    let callbacks = match index[TLS] {
        Some(_) => Some(tls_callbacks(pool, &fills[RDATA_AT])?),
        None => None,
    };
    let shape = PeShape {
        sections,
        imports,
        tls: index[TLS].map(|section| TlsShape {
            section,
            align: fills[TLS].align as u32,
            callbacks: callbacks.map(|off| {
                let rdata = index[RDATA_AT].expect("a callback list fills .rdata");
                (rdata, off as u32)
            }),
        }),
        exception: index[PDATA],
        base_relocs: live.base_relocs,
    };
    let mut at = HashMap::new();
    for (k, fill) in fills.iter().enumerate() {
        for &(key, off) in &fill.at {
            at.insert(
                key,
                (index[k].expect("a section with inputs is laid out"), off),
            );
        }
    }
    let commons = common_offs
        .into_iter()
        .map(|(n, off)| (n, (index[BSS_AT].expect("commons fill .bss"), off)))
        .collect();
    Ok(Placed {
        shape,
        at,
        commons,
        stubs: (index[TEXT].unwrap_or(0), stubs_off),
        import_at,
        pdata: index[PDATA],
    })
}

/// The offset in `.rdata` of the TLS callback array: 8 bytes past
/// [`TLS_CALLBACKS_START`], which must be there.
fn tls_callbacks(pool: &Pool<'_>, rdata: &Fill) -> Result<u64, PeLinkError> {
    let Ok(Some(Loc::Section {
        member,
        ordinal,
        offset,
    })) = pool.by_name(TLS_CALLBACKS_START.as_bytes(), None)
    else {
        return Err(PeLinkError::TlsCallbacks);
    };
    rdata
        .at
        .iter()
        .find(|&&(key, _)| key == (member, ordinal))
        .map(|&(_, off)| off + offset + 8)
        .ok_or(PeLinkError::TlsCallbacks)
}

type Imports = (Vec<PeImport>, HashMap<u32, (usize, usize)>);

/// The import table of the imports `live` uses, DLLs and functions in
/// first-use order.
fn imports(pool: &Pool<'_>, live: &Live<'_>) -> Result<Imports, PeLinkError> {
    let mut out: Vec<PeImport> = Vec::new();
    let mut at = HashMap::new();
    for &n in &live.imports {
        let i = &pool.imports[n as usize];
        let text = |b: &[u8]| String::from_utf8_lossy(b).into_owned();
        let ImportBy::Name { name, .. } = i.import_by() else {
            return Err(PeLinkError::OrdinalImport {
                symbol: text(i.symbol),
            });
        };
        let dll = text(i.dll);
        let d = match out.iter().position(|p| p.dll.eq_ignore_ascii_case(&dll)) {
            Some(d) => d,
            None => {
                out.push(PeImport {
                    dll,
                    symbols: Vec::new(),
                });
                out.len() - 1
            }
        };
        at.insert(n, (d, out[d].symbols.len()));
        out[d].symbols.push(text(name));
    }
    Ok((out, at))
}
