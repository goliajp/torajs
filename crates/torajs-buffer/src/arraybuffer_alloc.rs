//! The one writer of `Tag::ArrayBuffer`. A typed array or a DataView
//! is minted over a buffer the caller already holds, so every buffer
//! world starts here; the link reads whether this entry's text is live
//! to tell whether a program can hold a buffer at all.

use core::ffi::c_void;

use torajs_rc::Tag;

use crate::arraybuffer::{BYTE_LEN_OFF, CELL_SIZE, DATA_OFF, MAX_BYTE_LEN_OFF, NOT_RESIZABLE};

/// §25.1.3.1 AllocateArrayBuffer, minus the prototype plumbing.
/// `max` is [`NOT_RESIZABLE`] for a fixed-length buffer; otherwise
/// the whole maximum is reserved now (see the module note).
///
/// Answers a raw cell pointer, or null when the reservation fails —
/// callers turn that into the §25.1.3.1 step 4 RangeError.
#[inline]
pub fn allocate(len: i64, max: i64) -> *mut c_void {
    __torajs_arraybuffer_allocate(len, max)
}

/// [`allocate`]'s body. It stays a symbol of its own, never inlined,
/// in every crate that links this one. A new way to mint a buffer cell
/// goes through it.
#[inline(never)]
#[unsafe(no_mangle)]
pub extern "C" fn __torajs_arraybuffer_allocate(len: i64, max: i64) -> *mut c_void {
    let reserve = if max == NOT_RESIZABLE { len } else { max };
    // A zero-length buffer is legal and still needs a distinguishable
    // non-null `data` — null means detached, and a fresh buffer is
    // not detached. One byte is the cheapest way to keep that
    // predicate honest.
    let alloc_bytes = if reserve == 0 { 1 } else { reserve as usize };
    unsafe {
        let Ok(data_layout) = core::alloc::Layout::from_size_align(alloc_bytes, 8) else {
            return core::ptr::null_mut();
        };
        let data = std::alloc::alloc_zeroed(data_layout);
        if data.is_null() {
            return core::ptr::null_mut();
        }
        let layout = core::alloc::Layout::from_size_align(CELL_SIZE, 8).unwrap();
        let cell = std::alloc::alloc_zeroed(layout);
        *(cell as *mut u32) = 1;
        *(cell.add(4) as *mut u16) = Tag::ArrayBuffer as u16;
        *(cell.add(DATA_OFF) as *mut *mut u8) = data;
        *(cell.add(BYTE_LEN_OFF) as *mut i64) = len;
        *(cell.add(MAX_BYTE_LEN_OFF) as *mut i64) = max;
        cell as *mut c_void
    }
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};

    /// Every `.rs` file under `dir`, recursively.
    fn sources(dir: &Path, out: &mut Vec<PathBuf>) {
        for e in std::fs::read_dir(dir).unwrap() {
            let p = e.unwrap().path();
            if p.is_dir() {
                if p.file_name().is_some_and(|n| n != "target") {
                    sources(&p, out);
                }
            } else if p.extension().is_some_and(|x| x == "rs") {
                out.push(p);
            }
        }
    }

    /// A file's lines before its inline test module, comments dropped.
    fn prod_lines(text: &str) -> Vec<(usize, &str)> {
        let mut out = Vec::new();
        let mut lines = text.lines().enumerate().peekable();
        while let Some((i, l)) = lines.next() {
            let t = l.trim();
            if t == "#[cfg(test)]" && lines.peek().is_some_and(|(_, n)| n.trim() == "mod tests {") {
                break;
            }
            if !t.starts_with("//") {
                out.push((i + 1, l));
            }
        }
        out
    }

    /// The link's buffer stubs rest on two facts of the runtime
    /// sources: `Tag::ArrayBuffer` has one writer, the allocation
    /// entry, and the two view tags are written only by mints that
    /// take a buffer the caller holds and keep a reference to it. The
    /// SharedArrayBuffer tag, not yet a `Tag` variant, has one writer
    /// too, torajs-sab's `adopt`. Any line of any crate that writes one
    /// of the four tags (by name, by an alias constant or by number)
    /// into a cell is listed here.
    #[test]
    fn the_buffer_family_tags_have_the_known_writers() {
        use torajs_rc::Tag;
        let crates = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
        let mut files = Vec::new();
        sources(&crates, &mut files);
        assert!(
            files.len() > 100,
            "the source walk found {} files",
            files.len()
        );
        let tags = [
            ("ArrayBuffer", Tag::ArrayBuffer as u16),
            ("TypedArray", Tag::TypedArray as u16),
            ("DataView", Tag::DataView as u16),
            (
                "SharedArrayBuffer",
                torajs_abi::tag::TAG_SHARED_ARRAY_BUFFER,
            ),
        ];
        let texts: Vec<(PathBuf, String)> = files
            .into_iter()
            .map(|p| {
                let t = std::fs::read_to_string(&p).unwrap();
                (p, t)
            })
            .collect();
        // every spelling a line can write a tag with: the variant, a
        // constant bound to it, and in a u16 header store its number
        let mut spellings: Vec<(String, &str, bool)> = Vec::new();
        for (name, n) in tags {
            spellings.push((format!("Tag::{name}"), name, false));
            spellings.push((n.to_string(), name, true));
        }
        spellings.push((
            "TAG_SHARED_ARRAY_BUFFER".to_string(),
            "SharedArrayBuffer",
            false,
        ));
        for (_, text) in &texts {
            for (_, l) in prod_lines(text) {
                let l = l.trim();
                let l = l.strip_prefix("pub ").unwrap_or(l);
                let l = l.strip_prefix("(crate) ").unwrap_or(l);
                let Some(decl) = l.strip_prefix("const ") else {
                    continue;
                };
                for (name, _) in tags {
                    if decl.contains(&format!("Tag::{name} as u16")) {
                        let alias = decl.split(':').next().unwrap().trim().to_string();
                        spellings.push((alias, name, false));
                    }
                }
            }
        }
        let mut writes = Vec::new();
        for (path, text) in &texts {
            for (line, l) in prod_lines(text) {
                let header = l.contains(" as *mut u16) = ");
                if !(header || l.contains(".write(")) || l.contains("==") {
                    continue;
                }
                let rhs = l.rsplit(['=', '(']).next().unwrap_or("");
                let words: Vec<&str> = rhs
                    .split(|c: char| !c.is_alphanumeric() && c != '_' && c != ':')
                    .collect();
                for (spelling, name, header_only) in &spellings {
                    if (header || !header_only) && words.contains(&spelling.as_str()) {
                        let file = path.file_name().unwrap().to_string_lossy().into_owned();
                        writes.push((file, *name, line, l.trim().to_string()));
                    }
                }
            }
        }
        let mut found: Vec<(&str, &str)> =
            writes.iter().map(|(f, n, ..)| (f.as_str(), *n)).collect();
        found.sort_unstable();
        assert_eq!(
            found,
            [
                ("arraybuffer_alloc.rs", "ArrayBuffer"),
                ("dataview.rs", "DataView"),
                ("lib.rs", "SharedArrayBuffer"),
                ("typedarray_ctor.rs", "TypedArray"),
            ],
            "the buffer-family tag writers: {writes:#?}"
        );
        let body = |file: &str| {
            let (_, text) = texts.iter().find(|(p, _)| p.ends_with(file)).unwrap();
            text.clone()
        };
        // the allocation entry stays a symbol of its own
        assert!(body("arraybuffer_alloc.rs").contains(
            "#[inline(never)]\n#[unsafe(no_mangle)]\npub extern \"C\" fn __torajs_arraybuffer_allocate("
        ));
        // each view mint takes the buffer, keeps a reference, stores it
        for (file, tag) in [
            ("typedarray_ctor.rs", "TypedArray"),
            ("dataview.rs", "DataView"),
        ] {
            let text = body(file);
            let at = text.find(&format!("= Tag::{tag} as u16;")).unwrap();
            let start = text[..at].rfind("unsafe fn mint(").unwrap();
            let mint = &text[start..at + 200];
            assert!(mint.contains("buffer: AnyValue"), "{file}: {mint}");
            assert!(
                mint.contains("__torajs_anyv_rc_inc(buffer);"),
                "{file}: {mint}"
            );
            assert!(mint.contains("as *mut u64) = buffer;"), "{file}: {mint}");
        }
    }
}
