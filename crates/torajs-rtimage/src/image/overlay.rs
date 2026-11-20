//! The overlay of a runtime image: what an image built from the same
//! archives followed by more (the whole image) holds beyond the image
//! of the first archives alone (the default image), read back against
//! the default image's bytes, so the whole image is never stored or
//! assembled in full.
//!
//! An overlay is laid out as the whole image is, under its own magic so
//! [`Image::parse`] refuses it, with one difference: its blob holds only
//! the member bodies the default image does not. A member row's
//! `data_off` below the default image's blob length points into the
//! default image's blob; at or past it, into the overlay's own blob at
//! `data_off` minus that length. Everything else (archive and slot
//! rows, the symbol index, the names, every member's tables) is the
//! whole image's: a table names symbols by their rows in the whole
//! image's index.

use std::collections::HashMap;

use super::view::{Image, ImageError};
use super::{HEADER_LEN, MEMBER_LEN, SYM_LEN, VERSION};
use crate::archive::ArMember;
use crate::member_name::MemberName;

const OVERLAY_MAGIC: &[u8; 8] = b"TRIMO\0\0\0";

// header words, counted after the magic
const N_MEMBERS: usize = 3;
const BLOB_OFF: usize = 11;
const BLOB_LEN: usize = 12;
const TABLES_OFF: usize = 13;
const COLDS_OFF: usize = 15;

/// Why [`build_overlay`] refused its inputs.
#[derive(Debug, PartialEq, Eq)]
pub enum OverlayError {
    Default(ImageError),
    Whole(ImageError),
    /// An offset does not fit the image's 32-bit fields.
    TooLarge,
}

fn word(bytes: &[u8], i: usize) -> usize {
    u32::from_le_bytes(bytes[8 + 4 * i..12 + 4 * i].try_into().unwrap()) as usize
}

fn put(bytes: &mut [u8], at: usize, v: usize) -> Result<(), OverlayError> {
    let v = u32::try_from(v).map_err(|_| OverlayError::TooLarge)?;
    bytes[at..at + 4].copy_from_slice(&v.to_le_bytes());
    Ok(())
}

/// Member row `id`: its name, and its body's offset and length in the
/// image's blob.
fn member_row<'a>(img: &Image<'a>, id: usize) -> (&'a [u8], usize, usize) {
    let m = img.members_off + id * MEMBER_LEN;
    let (off, len) = (img.u32_at(m), img.u32_at(m + 4));
    let names: &'a [u8] = img.names;
    (
        &names[off..off + len],
        img.u32_at(m + 8),
        img.u32_at(m + 12),
    )
}

/// The overlay of `whole` over `default`: `whole` built from
/// `default`'s archives, in the same order, followed by more. A body
/// `default` holds under the same member name is not copied.
pub fn build_overlay(default: &[u8], whole: &[u8]) -> Result<Vec<u8>, OverlayError> {
    let d = Image::parse(default).map_err(OverlayError::Default)?;
    let w = Image::parse(whole).map_err(OverlayError::Whole)?;
    let mut in_default: HashMap<(&[u8], &[u8]), usize> = HashMap::new();
    for id in 0..word(default, N_MEMBERS) {
        let (name, off, len) = member_row(&d, id);
        in_default.insert((name, &d.blob[off..off + len]), off);
    }
    let blob_off = word(whole, BLOB_OFF);
    let mut out = whole[..blob_off].to_vec();
    out[..8].copy_from_slice(OVERLAY_MAGIC);
    let mut tail: Vec<u8> = Vec::new();
    for id in 0..word(whole, N_MEMBERS) {
        let (name, off, len) = member_row(&w, id);
        let body = &w.blob[off..off + len];
        let at = match in_default.get(&(name, body)) {
            Some(&at) => at,
            None => {
                tail.extend_from_slice(body);
                d.blob.len() + tail.len() - len
            }
        };
        put(&mut out, w.members_off + id * MEMBER_LEN + 8, at)?;
    }
    let tables_off = blob_off + tail.len();
    put(&mut out, 8 + 4 * BLOB_LEN, tail.len())?;
    put(&mut out, 8 + 4 * TABLES_OFF, tables_off)?;
    put(&mut out, 8 + 4 * COLDS_OFF, tables_off + w.tables.len())?;
    out.extend_from_slice(&tail);
    out.extend_from_slice(w.tables);
    out.extend_from_slice(w.colds);
    Ok(out)
}

/// A view over overlay bytes ([`build_overlay`]).
#[derive(Debug, Clone, Copy)]
pub struct Overlay<'a> {
    /// The whole image's rows, index and tables; its blob is empty.
    index: Image<'a>,
    tail: &'a [u8],
}

/// Read overlay bytes; the checks are [`Image::parse`]'s.
pub fn parse_overlay(bytes: &[u8]) -> Result<Overlay<'_>, ImageError> {
    if bytes.len() < HEADER_LEN {
        return Err(ImageError::Truncated);
    }
    if &bytes[..8] != OVERLAY_MAGIC {
        return Err(ImageError::BadMagic);
    }
    let f = |i: usize| word(bytes, i);
    if f(0) != VERSION as usize {
        return Err(ImageError::BadVersion(f(0) as u32));
    }
    let (n_archives, n_slots, n_members, n_syms) = (f(1), f(2), f(3), f(4));
    let (archives_off, slots_off, members_off, syms_off) = (f(5), f(6), f(7), f(8));
    let (names_off, names_len, blob_off, blob_len) = (f(9), f(10), f(11), f(12));
    let (tables_off, tables_len, colds_off, colds_len) = (f(13), f(14), f(15), f(16));
    let ends = [
        archives_off + n_archives * 8,
        slots_off + n_slots * 4,
        members_off + n_members * MEMBER_LEN,
        syms_off + n_syms * SYM_LEN,
        names_off + names_len,
        blob_off + blob_len,
        tables_off + tables_len,
        colds_off + colds_len,
    ];
    if ends.iter().any(|&e| e > bytes.len()) {
        return Err(ImageError::Truncated);
    }
    let index = Image {
        bytes,
        n_archives,
        n_syms,
        archives_off,
        slots_off,
        members_off,
        syms_off,
        names: &bytes[names_off..names_off + names_len],
        // a member body read through `Image::members` is out of bounds
        blob: &[],
        tables: &bytes[tables_off..tables_off + tables_len],
        colds: &bytes[colds_off..colds_off + colds_len],
        macho_cputype: f(17) as u32,
    };
    let tail = &bytes[blob_off..blob_off + blob_len];
    Ok(Overlay { index, tail })
}

impl<'a> Overlay<'a> {
    /// The whole image's archives, symbol index and member tables. It
    /// holds no member body: read those through [`Self::members_over`].
    pub fn index(&self) -> Image<'a> {
        self.index
    }

    /// The bytes of the bodies the default image does not hold.
    pub fn tail_len(&self) -> usize {
        self.tail.len()
    }

    /// The members of archive `archive_idx` of the whole image, in
    /// archive order, each body a slice into `default` (the image the
    /// overlay was built over) or into the overlay.
    pub fn members_over(
        &self,
        default: Image<'a>,
        archive_idx: usize,
    ) -> impl Iterator<Item = ArMember<'a>> + '_ {
        let ix = &self.index;
        let row = ix.archives_off + archive_idx * 8;
        let (start, count) = (ix.u32_at(row), ix.u32_at(row + 4));
        (start..start + count).map(move |slot| {
            let (name, off, len) = member_row(ix, ix.u32_at(ix.slots_off + slot * 4));
            let data = match off.checked_sub(default.blob.len()) {
                None => &default.blob[off..off + len],
                Some(at) => &self.tail[at..at + len],
            };
            ArMember {
                name: MemberName::from_image(name),
                data,
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::archive::parse_archive;
    use crate::image::tests::{archive_of, object_with};
    use crate::image::{MemberTables, build, build_reachable_from_members_with_tables};

    /// The default image of one archive and the whole image of it and
    /// an optional one; the optional archive repeats the default's
    /// `std.o` and holds an `a.o` of other bytes.
    fn images(tables: bool) -> (Vec<u8>, Vec<u8>, usize) {
        let shared = object_with(&["_core_x"], &[]);
        let a_o = object_with(&["_a"], &["_core_x"]);
        let opt_o = object_with(&["_opt"], &["_a", "_core_x"]);
        let other_a = object_with(&["_a2"], &[]);
        let a = archive_of(&[("a.o", &a_o), ("std.o", &shared)]);
        let opt = archive_of(&[("std.o", &shared), ("opt.o", &opt_o), ("a.o", &other_a)]);
        let new_bodies = opt_o.len() + other_a.len();
        if !tables {
            return (
                build(&[&a]).unwrap(),
                build(&[&a, &opt]).unwrap(),
                new_bodies,
            );
        }
        let with_tables = |archives: &[&[u8]]| {
            let parsed: Vec<_> = archives.iter().map(|b| parse_archive(b).unwrap()).collect();
            build_reachable_from_members_with_tables(&parsed, &mut |m, rows| {
                Ok(MemberTables {
                    table: format!("{} {:?}", m.name, rows.row("_core_x")).into_bytes(),
                    cold: format!("cold {} {:?}", m.name, rows.row("_opt")).into_bytes(),
                })
            })
            .unwrap()
        };
        (with_tables(&[&a]), with_tables(&[&a, &opt]), new_bodies)
    }

    #[test]
    fn an_overlay_reads_back_as_the_whole_image() {
        for tables in [false, true] {
            let (default, whole, new_bodies) = images(tables);
            let ov_bytes = build_overlay(&default, &whole).unwrap();
            let (d, w) = (
                Image::parse(&default).unwrap(),
                Image::parse(&whole).unwrap(),
            );
            let ov = parse_overlay(&ov_bytes).unwrap();
            let ix = ov.index();
            assert_eq!(ov.tail_len(), new_bodies, "tables {tables}");
            assert_eq!(ix.archive_count(), w.archive_count());
            assert_eq!(ix.member_cpus(), w.member_cpus());
            assert_eq!(
                ix.symbols().collect::<Vec<_>>(),
                w.symbols().collect::<Vec<_>>()
            );
            let in_default = default.as_ptr_range();
            for a in 0..w.archive_count() {
                let got: Vec<_> = ov.members_over(d, a).collect();
                let want: Vec<_> = w.members(a).collect();
                assert_eq!(got.len(), want.len());
                for (i, (g, m)) in got.iter().zip(&want).enumerate() {
                    assert_eq!((g.name, g.data), (m.name, m.data), "{a}/{i}");
                    assert_eq!(ix.member_table(a, i), w.member_table(a, i));
                    assert_eq!(ix.member_cold_table(a, i), w.member_cold_table(a, i));
                    let shared = d.members(0).any(|x| (x.name, x.data) == (m.name, m.data));
                    assert_eq!(in_default.contains(&g.data.as_ptr()), shared, "{a}/{i}");
                }
            }
        }
    }

    #[test]
    fn an_overlay_is_not_an_image_and_an_image_is_not_an_overlay() {
        let (default, whole, _) = images(false);
        let ov = build_overlay(&default, &whole).unwrap();
        assert_eq!(Image::parse(&ov).unwrap_err(), ImageError::BadMagic);
        assert_eq!(parse_overlay(&whole).unwrap_err(), ImageError::BadMagic);
        assert_eq!(parse_overlay(b"TRIMO").unwrap_err(), ImageError::Truncated);
        assert_eq!(
            build_overlay(b"nope", &whole).unwrap_err(),
            OverlayError::Default(ImageError::Truncated)
        );
        assert_eq!(
            build_overlay(&default, &ov).unwrap_err(),
            OverlayError::Whole(ImageError::BadMagic)
        );
    }

    #[test]
    fn an_overlay_of_an_image_over_itself_holds_no_body() {
        let (default, _, _) = images(true);
        let ov = build_overlay(&default, &default).unwrap();
        assert_eq!(parse_overlay(&ov).unwrap().tail_len(), 0);
    }
}
