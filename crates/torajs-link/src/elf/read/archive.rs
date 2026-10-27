//! System V / GNU `ar` archives, the form rustc writes a staticlib in
//! for an ELF target.
//!
//! Same 60-byte member headers as the BSD form; the names differ:
//! - `name/` — a name of up to 15 bytes, ended by `/`
//! - `/N` — a long name at byte `N` of the `//` member, ended by `/\n`
//! - `/` and `/SYM64/` — the symbol index, skipped: the link reads every
//!   member's own symbol table
//! - `//` — the long-name table itself

use torajs_rtimage::archive::{AR_HEADER_SIZE, AR_MAGIC, ArMember};
use torajs_rtimage::member_name::MemberName;

/// Why bytes are not a GNU archive this reader takes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GnuArError {
    /// No `!<arch>\n` at the start.
    BadMagic,
    /// A header at `offset` runs past the end, or its terminator is
    /// not `` `\n ``.
    BadHeader { offset: usize },
    /// The size field at `offset` is not decimal, or the payload runs
    /// past the end.
    BadSize { offset: usize },
    /// A `/N` name at `offset` points outside the `//` table, or comes
    /// before one.
    BadLongName { offset: usize },
    /// A member name is not UTF-8.
    NameNotUtf8 { offset: usize },
}

/// Every object member of `bytes`, in archive order.
pub fn parse_gnu_archive(bytes: &[u8]) -> Result<Vec<ArMember<'_>>, GnuArError> {
    if !bytes.starts_with(AR_MAGIC) {
        return Err(GnuArError::BadMagic);
    }
    let mut members = Vec::new();
    let mut long_names: Option<&[u8]> = None;
    let mut at = AR_MAGIC.len();
    while at < bytes.len() {
        let header = bytes
            .get(at..at + AR_HEADER_SIZE)
            .filter(|h| &h[58..60] == b"`\n")
            .ok_or(GnuArError::BadHeader { offset: at })?;
        let size = decimal(trim(&header[48..58])).ok_or(GnuArError::BadSize { offset: at })?;
        let start = at + AR_HEADER_SIZE;
        let data = bytes
            .get(start..start + size)
            .ok_or(GnuArError::BadSize { offset: at })?;
        let raw = trim(&header[..16]);
        match raw {
            b"/" | b"/SYM64/" => {}
            b"//" => long_names = Some(data),
            _ => {
                let name = member_name(raw, long_names, at)?;
                let name = std::str::from_utf8(name)
                    .map_err(|_| GnuArError::NameNotUtf8 { offset: at })?;
                members.push(ArMember {
                    name: MemberName::new(name),
                    data,
                });
            }
        }
        at = start + size + (size & 1);
    }
    Ok(members)
}

fn member_name<'a>(
    raw: &'a [u8],
    long_names: Option<&'a [u8]>,
    at: usize,
) -> Result<&'a [u8], GnuArError> {
    let Some(index) = raw.strip_prefix(b"/") else {
        return Ok(raw.strip_suffix(b"/").unwrap_or(raw));
    };
    let bad = GnuArError::BadLongName { offset: at };
    let table = long_names.ok_or(bad.clone())?;
    let from = decimal(index).ok_or(bad.clone())?;
    let rest = table.get(from..).ok_or(bad.clone())?;
    let end = rest.windows(2).position(|w| w == b"/\n").ok_or(bad)?;
    Ok(&rest[..end])
}

fn trim(b: &[u8]) -> &[u8] {
    let end = b.iter().rposition(|&c| c != b' ').map_or(0, |i| i + 1);
    &b[..end]
}

fn decimal(b: &[u8]) -> Option<usize> {
    if b.is_empty() {
        return None;
    }
    b.iter().try_fold(0usize, |n, &d| {
        d.is_ascii_digit()
            .then(|| n.checked_mul(10)?.checked_add(usize::from(d - b'0')))?
    })
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    fn push_member(out: &mut Vec<u8>, name: &[u8], data: &[u8]) {
        let mut h = [b' '; AR_HEADER_SIZE];
        h[..name.len()].copy_from_slice(name);
        let size = data.len().to_string();
        h[48..48 + size.len()].copy_from_slice(size.as_bytes());
        h[58..60].copy_from_slice(b"`\n");
        out.extend_from_slice(&h);
        out.extend_from_slice(data);
        if !data.len().is_multiple_of(2) {
            out.push(b'\n');
        }
    }

    /// A GNU archive of `members`, with a symbol index and a long-name
    /// table the way rustc writes them.
    pub(crate) fn gnu_archive(members: &[(&str, &[u8])]) -> Vec<u8> {
        let mut table = Vec::new();
        let mut names = Vec::new();
        for (name, _) in members {
            if name.len() > 15 {
                names.push(format!("/{}", table.len()).into_bytes());
                table.extend_from_slice(name.as_bytes());
                table.extend_from_slice(b"/\n");
            } else {
                names.push(format!("{name}/").into_bytes());
            }
        }
        let mut out = AR_MAGIC.to_vec();
        push_member(&mut out, b"/", &[0, 0, 0, 0]);
        push_member(&mut out, b"//", &table);
        for ((_, data), name) in members.iter().zip(&names) {
            push_member(&mut out, name, data);
        }
        out
    }

    #[test]
    fn reads_short_and_long_names_and_skips_the_index() {
        let long = "std-0123456789abcdef.std.a1b2c3-cgu.07.rcgu.o";
        let ar = gnu_archive(&[("a.o", b"odd"), (long, b"even"), ("b.o", b"x")]);
        let m = parse_gnu_archive(&ar).unwrap();
        let names: Vec<String> = m.iter().map(|m| m.name.to_string()).collect();
        assert_eq!(names, ["a.o", long, "b.o"]);
        assert_eq!(m[0].data, b"odd");
        assert_eq!(m[1].data, b"even");
        assert_eq!(m[2].data, b"x");
    }

    #[test]
    fn refuses_a_long_name_outside_the_table() {
        let mut ar = AR_MAGIC.to_vec();
        push_member(&mut ar, b"/40", b"zz");
        assert_eq!(
            parse_gnu_archive(&ar).err(),
            Some(GnuArError::BadLongName { offset: 8 })
        );
        assert_eq!(
            parse_gnu_archive(b"!<arch>").err(),
            Some(GnuArError::BadMagic)
        );
    }
}
