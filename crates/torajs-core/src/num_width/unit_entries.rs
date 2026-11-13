//! A unit module's entry takes and answers any number under the opaque
//! mode (`UnitMarks::is_entry`): code compiled apart from the unit calls
//! it, so no call site the program shows can narrow its parameters or
//! its return to the integer lane. Each one seeds the F64 fixpoint.

use super::Analysis;
use super::container::canon_key_frozen;

pub(super) fn seed(a: &mut Analysis<'_>) {
    let units = &a.ast.units;
    if !units.opaque {
        return;
    }
    let mut keys = Vec::new();
    for (f, params) in a.fn_params.iter().filter(|(f, _)| units.is_entry(f)) {
        keys.extend(params.iter().map(|p| a.keys.param(f, p)));
        keys.push(a.keys.ret(f));
    }
    let seeds = keys
        .into_iter()
        .map(|k| canon_key_frozen(&a.uf, &a.keys, k));
    a.seeds.extend(seeds.collect::<Vec<_>>());
}
