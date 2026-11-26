//! The flags of a server's credentials: `-signing-prefs`, and those that
//! add credentials and act on the one added last.

use super::{Parsed, flags, run, server, unimplemented};
use torajs_tls::SignatureScheme;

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
