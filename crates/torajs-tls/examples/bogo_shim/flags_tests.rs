use super::{Flags, Parsed, parse};
use torajs_tls::SignatureScheme;

const SERVER: &[&str] = &["-server", "-cert-file", "c.pem", "-key-file", "k.pem"];

fn run(args: &[&str]) -> Parsed {
    let args: Vec<Vec<u8>> = args.iter().map(|a| a.as_bytes().to_vec()).collect();
    parse(&args)
}

fn server(extra: &[&str]) -> Parsed {
    run(&[SERVER, extra].concat())
}

fn flags(parsed: Parsed) -> Flags {
    match parsed {
        Parsed::Run(f) => *f,
        other => panic!("{other:?}"),
    }
}

fn unimplemented(parsed: Parsed) -> String {
    match parsed {
        Parsed::Unimplemented(flag) => flag,
        other => panic!("{other:?}"),
    }
}

#[test]
fn server_reads_client_auth_flags() {
    let f = flags(server(&[
        "-require-any-client-certificate",
        "-verify-peer",
        "-verify-fail",
        "-use-custom-verify-callback",
        "-trust-cert",
        "anchor.pem",
        "-verify-prefs",
        "2052",
        "-expect-peer-signature-algorithm",
        "2052",
        "-expect-peer-cert-file",
        "chain.pem",
        "-use-client-ca-list",
        "<EMPTY>",
        "-server-preference",
    ]));
    assert!(f.require_client_cert && f.verify_peer && f.verify_fail && f.custom_verify);
    assert!(f.client_auth());
    assert_eq!(f.verify_prefs, [SignatureScheme::RsaPssRsaeSha256]);
    assert_eq!(f.expect_peer_signature, Some(0x0804));
    assert_eq!(f.expect_peer_cert_file.as_deref(), Some("chain.pem"));
}

#[test]
fn either_auth_flag_asks_for_a_certificate() {
    assert!(flags(server(&["-verify-peer"])).client_auth());
    assert!(flags(server(&["-require-any-client-certificate"])).client_auth());
    assert!(!flags(server(&[])).client_auth());
}

#[test]
fn server_drops_the_anchor_without_the_client_guard() {
    let f = flags(server(&["-trust-cert", "a.pem", "-verify-peer"]));
    assert!(f.verify_peer);
    // the client's guard stays: an anchor it would be held to
    let client = ["-trust-cert", "a.pem", "-verify-peer"];
    assert_eq!(unimplemented(run(&client)), "-trust-cert");
}

#[test]
fn server_without_client_auth_refuses_verify_prefs() {
    assert_eq!(
        unimplemented(server(&["-verify-prefs", "2052"])),
        "-verify-prefs"
    );
}

#[test]
fn verify_prefs_outside_the_registry_stay_unimplemented() {
    // Ed25519
    let parsed = server(&["-verify-peer", "-verify-prefs", "2055"]);
    assert_eq!(unimplemented(parsed), "-verify-prefs");
}

#[test]
fn named_client_ca_list_is_unimplemented() {
    let parsed = server(&["-verify-peer", "-use-client-ca-list", "3000"]);
    assert_eq!(unimplemented(parsed), "-use-client-ca-list");
    flags(server(&["-verify-peer", "-use-client-ca-list", "<NULL>"]));
}

#[test]
fn server_only_flags_on_a_client_are_unimplemented() {
    for flag in ["-require-any-client-certificate", "-server-preference"] {
        assert_eq!(unimplemented(run(&[flag])), flag);
    }
    let parsed = run(&["-expect-peer-cert-file", "chain.pem"]);
    assert_eq!(unimplemented(parsed), "-expect-peer-cert-file");
}

#[test]
fn client_reads_its_verification_flags() {
    let f = flags(run(&[
        "-verify-peer",
        "-verify-fail",
        "-use-custom-verify-callback",
        "-verify-prefs",
        "1027",
        "-expect-peer-signature-algorithm",
        "1027",
    ]));
    assert!(f.verify_peer && f.verify_fail && f.custom_verify);
    assert_eq!(f.verify_prefs, [SignatureScheme::EcdsaSecp256r1Sha256]);
}

#[test]
fn client_only_flags_on_a_server_are_unimplemented() {
    assert_eq!(
        unimplemented(server(&["-host-name", "a.test"])),
        "-host-name"
    );
}

#[test]
fn signing_prefs_keep_their_order() {
    let f = flags(server(&[
        "-signing-prefs",
        "2054",
        "-signing-prefs",
        "1027",
    ]));
    assert_eq!(
        f.signing_prefs,
        [
            SignatureScheme::RsaPssRsaeSha512,
            SignatureScheme::EcdsaSecp256r1Sha256
        ]
    );
    assert!(flags(server(&[])).signing_prefs.is_empty());
}

#[test]
fn signing_prefs_drop_code_points_the_crate_lacks() {
    // a scheme of the runner's own and rsa_pkcs1_sha256
    let f = flags(server(&[
        "-signing-prefs",
        "65281",
        "-signing-prefs",
        "1025",
    ]));
    assert_eq!(f.signing_prefs, [SignatureScheme::RsaPkcs1Sha256]);
}

#[test]
fn signing_prefs_left_empty_are_unimplemented() {
    // Ed25519, then ecdsa_sha1
    let parsed = server(&["-signing-prefs", "2055", "-signing-prefs", "515"]);
    assert_eq!(unimplemented(parsed), "-signing-prefs 2055 515");
    assert_eq!(
        unimplemented(run(&["-signing-prefs", "2052"])),
        "-signing-prefs"
    );
}
