//! Host globals by target profile. A name here exists only on the
//! profiles it lists; every other name exists on every profile.
//!
//! The namespace reads of a built-in module's wrapper bodies use the
//! reserved spellings (`__torajs_fs`), which count as the name a
//! program spells (`fs`).

use torajs_target::{Profile, TABLE};

use crate::modules::load_builtin::namespace_spelling;

const OS_HOSTS: &[Profile] = &[Profile::Native, Profile::Wasi];

const HOST_NAMES: [(&str, &[Profile]); 5] = [
    ("process", OS_HOSTS),
    ("Bun", OS_HOSTS),
    ("fs", OS_HOSTS),
    ("fs_promises", OS_HOSTS),
    ("fetch", OS_HOSTS),
];

/// The profiles `name` exists on, when it is a host global at all.
fn profiles_of(name: &str) -> Option<&'static [Profile]> {
    let spelled = namespace_spelling(name);
    (HOST_NAMES.iter())
        .find(|(n, _)| *n == spelled)
        .map(|(_, p)| *p)
}

/// Whether a program compiled for `profile` may name the global `name`.
pub(crate) fn available(name: &str, profile: Profile) -> bool {
    profiles_of(name).is_none_or(|ps| ps.contains(&profile))
}

/// The type error for naming the host global `name` on a profile that
/// lacks it, listing the targets that have it; `None` when the name
/// exists there.
pub(crate) fn unavailable_error(name: &str, profile: Profile) -> Option<String> {
    let profiles = profiles_of(name)?;
    if profiles.contains(&profile) {
        return None;
    }
    let groups: Vec<String> = (profiles.iter())
        .map(|&p| {
            let triples: Vec<&str> = (TABLE.iter())
                .filter(|t| t.profile == p)
                .map(|t| t.triple)
                .collect();
            format!("{} ({})", triples.join(", "), p.name())
        })
        .collect();
    Some(format!(
        "`{}` is not available on target profile {}; available on: {}",
        namespace_spelling(name),
        profile.name(),
        groups.join("; ")
    ))
}

#[cfg(test)]
mod tests;
