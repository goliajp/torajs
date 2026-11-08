//! Grouped sections: an input section named `base$suffix` merges into
//! the output section `base`, the inputs ordered by their whole name.
//! That order is how `.CRT$XCA` .. `.CRT$XCZ` bracket the initializer
//! pointers and `.tls` .. `.tls$ZZZ` the TLS template.

use std::collections::HashMap;

/// The output section an input section named `name` merges into, and
/// the part after the first `$` (empty without one): `.CRT$XCU` is
/// (`.CRT`, `XCU`).
pub fn section_group(name: &[u8]) -> (&[u8], &[u8]) {
    match name.iter().position(|&c| c == b'$') {
        Some(at) => (&name[..at], &name[at + 1..]),
        None => (name, &[]),
    }
}

/// One output section and the inputs merged into it, in layout order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SectionGroup<'n, K> {
    pub name: &'n [u8],
    pub members: Vec<K>,
}

/// An output section's name and its inputs, each with its own name.
type Pending<'n, K> = (&'n [u8], Vec<(&'n [u8], K)>);

/// `sections`, each a key and its input section name, grouped by
/// output section: groups in the order their first input appears,
/// inputs sorted by name, inputs with equal names in the order given.
pub fn group_sections<'n, K: Copy>(sections: &[(K, &'n [u8])]) -> Vec<SectionGroup<'n, K>> {
    let mut at: HashMap<&[u8], usize> = HashMap::new();
    let mut groups: Vec<Pending<'n, K>> = Vec::new();
    for &(key, name) in sections {
        let base = section_group(name).0;
        let i = *at.entry(base).or_insert_with(|| {
            groups.push((base, Vec::new()));
            groups.len() - 1
        });
        groups[i].1.push((name, key));
    }
    groups
        .into_iter()
        .map(|(name, mut members)| {
            // stable: equal names keep their input order
            members.sort_by(|a, b| a.0.cmp(b.0));
            SectionGroup {
                name,
                members: members.into_iter().map(|(_, k)| k).collect(),
            }
        })
        .collect()
}
