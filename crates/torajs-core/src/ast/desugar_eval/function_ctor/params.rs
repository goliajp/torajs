//! The parameter-text half of the dynamic-function assembly: the
//! sloppy duplicate-parameter rename. Moved verbatim out of the parent.

/// The sloppy half of the duplicate-parameter answer (call-site doc at
/// the assembly step): rename every occurrence but the last to a fresh
/// synthetic, only for a plain comma list of simple identifiers.
pub(super) fn dedupe_sloppy_params(params: &str) -> String {
    let segs: Vec<&str> = params.split(',').map(str::trim).collect();
    if segs.len() < 2 || !segs.iter().all(|s| is_simple_ident(s)) {
        return params.to_string();
    }
    let mut out: Vec<String> = Vec::with_capacity(segs.len());
    for (i, seg) in segs.iter().enumerate() {
        if segs[i + 1..].iter().any(|l| l == seg) {
            out.push(format!("__dupparam_{i}"));
        } else {
            out.push((*seg).to_string());
        }
    }
    out.join(",")
}

fn is_simple_ident(s: &str) -> bool {
    let mut chars = s.chars();
    chars
        .next()
        .is_some_and(|c| c.is_ascii_alphabetic() || c == '_' || c == '$')
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '$')
}
