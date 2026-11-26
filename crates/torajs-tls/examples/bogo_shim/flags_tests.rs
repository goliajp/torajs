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
fn client_ca_list_reads_hex_names() {
    let f = flags(server(&[
        "-verify-peer",
        "-use-client-ca-list",
        "3000,30010a",
    ]));
    assert_eq!(f.client_ca_list, [vec![0x30, 0x00], vec![0x30, 0x01, 0x0a]]);
    for none in ["<NULL>", "<EMPTY>"] {
        let f = flags(server(&["-verify-peer", "-use-client-ca-list", none]));
        assert!(f.client_ca_list.is_empty());
    }
    for bad in ["300", "30zz", "+f", "3000,", ""] {
        let parsed = server(&["-verify-peer", "-use-client-ca-list", bad]);
        assert!(matches!(parsed, Parsed::Malformed(_)), "{bad}: {parsed:?}");
    }
    // without a CertificateRequest the names would go nowhere
    let parsed = server(&["-use-client-ca-list", "3000"]);
    assert_eq!(unimplemented(parsed), "-use-client-ca-list");
}

#[test]
fn expect_peer_verify_pref_is_a_repeated_decimal_server_flag() {
    let f = flags(server(&[
        "-expect-peer-verify-pref",
        "2052",
        "-expect-peer-verify-pref",
        "2055",
    ]));
    assert_eq!(f.expect_peer_verify_prefs, [0x0804, 0x0807]);
    let parsed = server(&["-expect-peer-verify-pref", "0x0804"]);
    assert!(matches!(parsed, Parsed::Malformed(_)), "{parsed:?}");
    let parsed = run(&["-expect-peer-verify-pref", "2052"]);
    assert_eq!(unimplemented(parsed), "-expect-peer-verify-pref");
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
        f.credential.signing_prefs,
        [
            SignatureScheme::RsaPssRsaeSha512,
            SignatureScheme::EcdsaSecp256r1Sha256
        ]
    );
    assert!(flags(server(&[])).credential.signing_prefs.is_empty());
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
    assert_eq!(
        f.credential.signing_prefs,
        [SignatureScheme::RsaPkcs1Sha256]
    );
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

#[test]
fn credential_flags_act_on_the_credential_added_last() {
    let f = flags(server(&[
        "-signing-prefs",
        "2052",
        "-new-x509-credential",
        "-cert-file",
        "a.pem",
        "-key-file",
        "a.key",
        "-signing-prefs",
        "2053",
        "-new-x509-credential",
        "-cert-file",
        "b.pem",
        "-key-file",
        "b.key",
        "-expect-selected-credential",
        "-1",
    ]));
    assert_eq!(f.credential.cert_file.as_deref(), Some("c.pem"));
    assert_eq!(
        f.credential.signing_prefs,
        [SignatureScheme::RsaPssRsaeSha256]
    );
    let files: Vec<_> = f
        .server_credentials()
        .map(|c| c.cert_file.as_deref().unwrap())
        .collect();
    assert_eq!(files, ["a.pem", "b.pem", "c.pem"]);
    assert_eq!(
        f.credentials[0].signing_prefs,
        [SignatureScheme::RsaPssRsaeSha384]
    );
    assert!(f.credentials[1].signing_prefs.is_empty());
    assert_eq!(f.expect_selected_credential, Some(-1));
    let numbers: Vec<i64> = (0..3).map(|i| f.credential_number(i)).collect();
    assert_eq!(numbers, [0, 1, -1]);
}

#[test]
fn a_server_may_have_added_credentials_only() {
    let f = flags(run(&[
        "-server",
        "-new-x509-credential",
        "-cert-file",
        "a.pem",
        "-key-file",
        "a.key",
    ]));
    assert_eq!(f.server_credentials().count(), 1);
    assert_eq!(f.credential_number(0), 0);
    let missing = "-server without -cert-file and -key-file";
    assert_eq!(unimplemented(run(&["-server"])), missing);
    assert_eq!(
        unimplemented(run(&["-server", "-key-file", "k.pem"])),
        missing
    );
    let incomplete = run(&["-server", "-new-x509-credential", "-cert-file", "a.pem"]);
    assert!(matches!(incomplete, Parsed::Malformed(_)));
}

#[test]
fn other_credentials_and_flags_are_unimplemented() {
    let rpk = server(&["-new-rpk-credential", "-cert-file", "a.pem"]);
    assert_eq!(unimplemented(rpk), "-new-rpk-credential");
    let issuer = server(&["-new-x509-credential", "-must-match-issuer"]);
    assert_eq!(unimplemented(issuer), "-must-match-issuer");
    assert_eq!(
        unimplemented(run(&["-new-x509-credential"])),
        "-new-x509-credential"
    );
}

#[test]
fn max_send_fragment_is_read_on_either_side() {
    let f = flags(server(&["-max-send-fragment", "512"]));
    assert_eq!(f.max_send_fragment, Some(512));
    let f = flags(run(&["-max-send-fragment", "1024"]));
    assert_eq!(f.max_send_fragment, Some(1024));
    assert_eq!(flags(server(&[])).max_send_fragment, None);
}

#[test]
fn reject_alpn_is_a_server_flag_without_select_alpn() {
    assert!(flags(server(&["-reject-alpn"])).reject_alpn);
    assert_eq!(unimplemented(run(&["-reject-alpn"])), "-reject-alpn");
    let both = server(&["-reject-alpn", "-select-alpn", "foo"]);
    assert_eq!(unimplemented(both), "-reject-alpn");
}

#[test]
fn expect_ems_is_read_and_no_renegotiation_is_taken() {
    let f = flags(run(&[
        "-expect-extended-master-secret",
        "-renegotiate-ignore",
        "-expect-total-renegotiations",
        "0",
    ]));
    assert!(f.expect_ems);
    assert!(!flags(run(&[])).expect_ems);
    let more = run(&["-expect-total-renegotiations", "1"]);
    assert_eq!(unimplemented(more), "-expect-total-renegotiations");
}
