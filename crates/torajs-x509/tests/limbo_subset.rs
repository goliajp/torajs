//! The x509-limbo cases outside the `bettertls` namespace, vendored in
//! `data/limbo/limbo-subset.json` (Apache-2.0, `data/limbo/LICENSE`).

// the shared reader also decodes hex, which limbo data does not use
#[allow(dead_code)]
#[path = "../src/test_json.rs"]
mod json;
mod limbo;

#[test]
fn limbo_subset() {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/data/limbo/limbo-subset.json"
    );
    let outcomes = limbo::run_all(&limbo::load(path));
    assert_eq!(outcomes.len(), 183);
    let deviations = limbo::known::deviations();
    assert_eq!(limbo::report(&outcomes, &deviations), 0);
    // every listed case is outside bettertls, so the subset holds them all
    assert_eq!(limbo::unseen(&outcomes, &deviations), Vec::<&str>::new());
}
