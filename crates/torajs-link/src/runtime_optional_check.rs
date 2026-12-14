//! What must hold of a default runtime image and a whole image built
//! from its archives followed by optional ones, before an overlay of
//! the whole image is embedded (`torajs_rtimage::image::build_overlay`).
//! Each check answers the offending names.
//!
//! - the optional archives come after every default archive, and each
//!   name of the default index keeps the archive that defines it, so
//!   the order a link searches the default archives in is unchanged;
//! - no default archive imports a name only an optional archive
//!   defines: such a default library would send many programs to the
//!   overlay, with no error to say so;
//! - the whole image's runtime closure leaves no name undefined that
//!   the default image's closure defines or does not reach: otherwise
//!   one optional group misses another it depends on.

use std::collections::BTreeSet;

use torajs_rtimage::archive_undef::member_undef_extern_names;
use torajs_rtimage::image::Image;
use torajs_rtimage::prune::nameable_by_program;

use crate::archive_link_extra_syms::collect_extra_defined_syms;
use crate::archives_merge::{
    ArchiveLinkError, compute_required_members_cached, merge_archive_indexes,
};
use crate::dead_strip_reach_cache::ReachCache;
use crate::exec_user_entries::UserDataGlobalEntry;
use crate::rtlinked_build::{PROGRAM_ONLY_TABLES, USER_TABLES, link_cfg, root_fn};

fn parse<'a>(what: &str, bytes: &'a [u8]) -> Result<Image<'a>, Vec<String>> {
    Image::parse(bytes).map_err(|e| vec![format!("{what} image: {e:?}")])
}

fn verdict(bad: Vec<String>) -> Result<(), Vec<String>> {
    if bad.is_empty() { Ok(()) } else { Err(bad) }
}

/// `whole` holds `default`'s archives followed by `n_optional` more,
/// and every name of `default`'s index is defined in `whole` by the
/// same archive.
pub fn optional_archives_last(
    default: &[u8],
    whole: &[u8],
    n_optional: usize,
) -> Result<(), Vec<String>> {
    let (d, w) = (parse("default", default)?, parse("whole", whole)?);
    if w.archive_count() != d.archive_count() + n_optional {
        return Err(vec![format!(
            "{} archives in the whole image, want {} + {n_optional}",
            w.archive_count(),
            d.archive_count()
        )]);
    }
    let moved = d.symbols().filter(|s| {
        let owner = w.find_symbol(s.name).map(|row| w.symbol_owner(row).0);
        owner != Some(s.archive_idx)
    });
    verdict(moved.map(|s| s.name.to_string()).collect())
}

/// No member of the first `n_default` archives of `whole` imports a
/// name that only a later archive defines.
pub fn default_never_imports_optional(whole: &[u8], n_default: usize) -> Result<(), Vec<String>> {
    let w = parse("whole", whole)?;
    let mut bad: Vec<String> = Vec::new();
    for a in 0..n_default.min(w.archive_count()) {
        for m in w.members(a) {
            let imports = match member_undef_extern_names(&m) {
                Ok(names) => names,
                Err(e) => {
                    bad.push(format!("{}: {e:?}", m.name));
                    continue;
                }
            };
            let optional = imports.into_iter().filter(|n| {
                w.find_symbol(n)
                    .is_some_and(|row| w.symbol_owner(row).0 >= n_default)
            });
            bad.extend(optional.map(|n| format!("{}: {n}", m.name)));
        }
    }
    verdict(bad)
}

/// The names `whole`'s runtime closure finds no definition for are
/// among those `default`'s finds none for.
pub fn no_new_undefined(default: &[u8], whole: &[u8]) -> Result<(), Vec<String>> {
    let before = undefined(default).map_err(|e| vec![format!("default image: {e}")])?;
    let after = undefined(whole).map_err(|e| vec![format!("whole image: {e}")])?;
    verdict(after.difference(&before).cloned().collect())
}

/// The names the closure of every name a program can reference leaves
/// undefined: no archive member and no dylib the linker binds defines
/// them. The runtime pre-strip walks the same closure and treats each
/// as the program's.
fn undefined(image: &[u8]) -> Result<BTreeSet<String>, String> {
    let merged = merge_archive_indexes(image).map_err(|e| format!("{e:?}"))?;
    let roots: Vec<&str> = merged
        .symbols()
        .filter(|(n, s)| nameable_by_program(n, merged.member(s.archive_idx, s.member_idx).name))
        .map(|(n, _)| n)
        .collect();
    let mut cfg = link_cfg(
        &[],
        root_fn(&roots),
        &USER_TABLES[..PROGRAM_ONLY_TABLES],
        &[],
    );
    let mut cache = ReachCache::default();
    let mut undefined: BTreeSet<String> = BTreeSet::new();
    loop {
        let extra = collect_extra_defined_syms(&cfg);
        match compute_required_members_cached(&cfg.funcs, &merged, &extra, &mut cache) {
            Ok(_) => return Ok(undefined),
            Err(ArchiveLinkError::UnresolvedExterns { names }) if !names.is_empty() => {
                undefined.extend(names.iter().cloned());
                cfg.data_globals
                    .extend(names.into_iter().map(|sym| UserDataGlobalEntry {
                        sym: crate::symbol::Definition::placeholder(
                            crate::symbol::ImageName::read(&sym),
                        ),
                        size: 8,
                        align_log2: 3,
                    }));
            }
            Err(e) => return Err(format!("member closure: {e:?}")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::macho::read::archive::{AR_HEADER_SIZE, AR_MAGIC};
    use crate::symbol::lt::CompiledFunction;
    use crate::symbol::lt::{CallTarget, Reloc, RelocKind};
    use torajs_codegen::frame::FrameLayout;

    /// An archive of one member holding `name`, which calls `callees`.
    fn archive(member: &str, name: &str, callees: &[&str]) -> Vec<u8> {
        let relocs = (callees.iter().enumerate())
            .map(|(i, c)| Reloc {
                byte_offset: 4 * i as u32,
                kind: RelocKind::CallSite {
                    target: CallTarget::Extern(crate::symbol::test_symbol(c)),
                },
            })
            .collect();
        let mut bytes = [0x00, 0x00, 0x00, 0x94].repeat(callees.len());
        bytes.extend_from_slice(&[0xC0, 0x03, 0x5F, 0xD6]);
        let f = CompiledFunction {
            name: crate::symbol::test_function(name),
            bytes,
            relocs,
            frame: FrameLayout::leaf_no_spill(),
            exported: false,
        };
        let data = crate::symbol::write_test_object(&[f]);
        let mut out = AR_MAGIC.to_vec();
        let mut header = [b' '; AR_HEADER_SIZE];
        header[..member.len()].copy_from_slice(member.as_bytes());
        header[16] = b'0';
        let size = data.len().to_string();
        header[48..48 + size.len()].copy_from_slice(size.as_bytes());
        header[58..60].copy_from_slice(b"`\n");
        out.extend_from_slice(&header);
        out.extend_from_slice(&data);
        if !data.len().is_multiple_of(2) {
            out.push(0);
        }
        out
    }

    fn image(archives: &[&[u8]]) -> Vec<u8> {
        torajs_rtimage::image::build(archives).unwrap()
    }

    #[test]
    fn optional_archives_must_follow_the_default_ones() {
        let a = archive("a.o", "_drain", &[]);
        let opt = archive("opt.o", "_opt", &["_drain"]);
        let default = image(&[&a]);
        assert_eq!(
            optional_archives_last(&default, &image(&[&a, &opt]), 1),
            Ok(())
        );
        // an optional archive ahead of the default one moves its names
        assert_eq!(
            optional_archives_last(&default, &image(&[&opt, &a]), 1),
            Err(vec!["_drain".to_string()])
        );
        assert!(optional_archives_last(&default, &image(&[&a, &opt]), 2).is_err());
    }

    #[test]
    fn a_default_archive_must_not_import_an_optional_name() {
        let a = archive("a.o", "_drain", &[]);
        let opt = archive("opt.o", "_opt", &["_drain"]);
        assert_eq!(
            default_never_imports_optional(&image(&[&a, &opt]), 1),
            Ok(())
        );
        let leaky = archive("a.o", "_drain", &["_opt"]);
        assert_eq!(
            default_never_imports_optional(&image(&[&leaky, &opt]), 1),
            Err(vec!["a.o: _opt".to_string()])
        );
    }

    #[test]
    fn a_whole_image_must_not_leave_a_new_name_undefined() {
        let a = archive("a.o", "_drain", &["_ext"]);
        let default = image(&[&a]);
        let opt = archive("opt.o", "_opt", &["_drain"]);
        assert_eq!(no_new_undefined(&default, &image(&[&a, &opt])), Ok(()));
        let needs_another = archive("opt.o", "_opt", &["_ghost", "_ext"]);
        assert_eq!(
            no_new_undefined(&default, &image(&[&a, &needs_another])),
            Err(vec!["_ghost".to_string()])
        );
    }
}
