//! The yield type a generator's declared return type stands for.

/// V3-18 wedge — strip the standard generator/iterator wrapper from
/// a return-type annotation per TS spec §3.6.4. Recognized shapes
/// (all single-arg, all collapsing to the inner yield type T):
///   Generator<T>          (also Generator<T, R, N> — extras ignored)
///   IterableIterator<T>
///   Iterator<T>
///   Iterable<T>
/// The parser's flat-ann encoder writes these as `Head<T>` (or
/// `Head<T|R|N>`), so a depth-aware scan for the first `<` and the
/// trailing `>` is enough.
pub(crate) fn unwrap_generator_return_ann(ann: &str) -> String {
    let Some(open) = ann.find('<') else {
        return ann.to_string();
    };
    if !ann.ends_with('>') {
        return ann.to_string();
    }
    let head = &ann[..open];
    if !matches!(
        head,
        "Generator" | "IterableIterator" | "Iterator" | "Iterable" | "AsyncGenerator"
    ) {
        return ann.to_string();
    }
    let inner = &ann[open + 1..ann.len() - 1];
    // Take only the first type-arg (yield type). TS Generator has
    // additional Return/Next type args; the subset runtime collapses
    // them so dropping is the only sensible thing.
    let mut depth: i32 = 0;
    for (i, b) in inner.bytes().enumerate() {
        match b {
            b'<' | b'(' => depth += 1,
            b'>' | b')' => depth -= 1,
            b'|' if depth == 0 => return inner[..i].to_string(),
            _ => {}
        }
    }
    inner.to_string()
}
