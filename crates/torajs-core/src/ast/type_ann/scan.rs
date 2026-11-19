//! Depth-aware scanners over the flat annotation string.

/// Split `s` at every depth-0 `|`, with both `(`/`)` and `<`/`>`
/// nesting. The `>` of a fn-type return arrow
/// (`Pair<__fn()->(number)|string>`) is not a generic closer: counting
/// it dropped the depth below zero and the depth-0 `|` between the
/// type args went unseen (`-` only precedes `>` in the return-arrow
/// spelling).
///
/// Angle nesting used to be opt-in, and the `__inlobj(` /
/// `__fn(` decoders opted out. That was never a real distinction:
/// a `|` inside `<..>` separates GENERIC ARGUMENTS in every one of
/// these spellings, never the marker's own fields or params. Opting
/// out cut `__fn(Map<string|number>)->(void)` into `Map<string` and
/// `number>`, so any multi-argument generic in a fn-type or inline
/// object type was a loud "unknown type" (single-argument ones
/// carry no `|` and survived, which is why it stayed hidden).
pub(crate) fn split_top_pipe(s: &str) -> Vec<&str> {
    let mut parts: Vec<&str> = Vec::new();
    let mut depth: i32 = 0;
    let mut last = 0usize;
    let mut prev: u8 = 0;
    for (i, &b) in s.as_bytes().iter().enumerate() {
        match b {
            b'<' => depth += 1,
            b'>' if prev == b'-' => {}
            b'>' => depth -= 1,
            b'(' => depth += 1,
            b')' => depth -= 1,
            b'|' if depth == 0 => {
                parts.push(&s[last..i]);
                last = i + 1;
            }
            _ => {}
        }
        prev = b;
    }
    if !s.is_empty() {
        parts.push(&s[last..]);
    }
    parts
}

/// Index of the `)` closing the marker's already-consumed `(`
/// (depth starts at 1), or None when unbalanced.
pub(crate) fn find_close_paren(rest: &str) -> Option<usize> {
    let mut depth: i32 = 1;
    for (i, &b) in rest.as_bytes().iter().enumerate() {
        match b {
            b'(' => depth += 1,
            b')' => {
                depth -= 1;
                if depth == 0 {
                    return Some(i);
                }
            }
            _ => {}
        }
    }
    None
}

/// Whether the annotation `base` (nullish members already stripped) is
/// a spelling only the compiler writes: an internal marker form
/// (`__fn(…)`, `__cls(…)`, `__inlobj(…)`) or a class a desugar pass
/// declares, whose name holds a `%` ([`crate::ast::desugar_names`]).
/// Both open on a `__` name cut short by a character no identifier
/// holds. Any other `__`-named class (`__Gen_x` included) is an
/// ordinary one, written by the program or by an injected global's
/// source, and a binding of it may hold anything.
pub(crate) fn compiler_spelled(base: &str) -> bool {
    let Some(rest) = base.strip_prefix("__") else {
        return false;
    };
    let word = |c: char| c.is_ascii_alphanumeric() || c == '_' || c == '$';
    matches!(
        rest.trim_start_matches(word).chars().next(),
        Some('%' | '(')
    )
}

#[cfg(test)]
mod compiler_spelled_tests {
    use super::compiler_spelled;

    #[test]
    fn desugar_classes_and_markers_are_compiler_spelled() {
        let made = [
            "__Gen%g",
            "__Gen%__genany_g",
            "__ClassExpr%3",
            "__ObjLit%1",
            "__InlIface%2",
            "__fn()->(void)",
            "__cls(C)",
        ];
        for s in made.into_iter().chain(["__inlobj(a:number)"]) {
            assert!(compiler_spelled(s), "{s}");
        }
    }

    #[test]
    fn other_dunder_classes_are_ordinary() {
        let ordinary = [
            "__Gen_x",
            "__ClassExpr_y",
            "__ObjLit_z",
            "__InlIface_w",
            "__URLPattern_Part",
            "__Request",
            "__Part",
            "__Part[]",
            "Part",
            "_Part",
        ];
        for s in ordinary {
            assert!(!compiler_spelled(s), "{s}");
        }
    }
}
