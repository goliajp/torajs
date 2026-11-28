//! Every in-scope x509-limbo case, from a `limbo.json` downloaded from
//! https://github.com/C2SP/x509-limbo and named by `LIMBO_JSON`:
//! `LIMBO_JSON=/path/to/limbo.json cargo test --release --test limbo_full -- --ignored`

// the shared reader also decodes hex, which limbo data does not use
#[allow(dead_code)]
#[path = "../src/test_json.rs"]
mod json;
mod limbo;

#[test]
#[ignore = "needs LIMBO_JSON naming the full x509-limbo corpus"]
fn limbo_full() {
    let path = std::env::var("LIMBO_JSON").expect("LIMBO_JSON names limbo.json");
    let outcomes = limbo::run_all(&limbo::load(&path));
    let deviations = limbo::known::deviations();
    assert_eq!(limbo::report(&outcomes, &deviations), 0);
    assert_eq!(limbo::unseen(&outcomes, &deviations), Vec::<&str>::new());
}
