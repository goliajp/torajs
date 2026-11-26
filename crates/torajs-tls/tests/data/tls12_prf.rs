// TLS 1.2 PRF known answers.
//
// SHA-256 and SHA-384 with the label "test label": the vectors Joseph
// Birr-Pixton posted to the IETF TLS mailing list on 2009-04-22, "TLS1.2
// PRF test vectors", attachment tls1.2-prf-test-vectors.txt
// (https://mailarchive.ietf.org/arch/msg/tls/fzVCzk-z3FShgGJ6DOXqM1ydxms/).
//
// SHA-256 master secret and key block: the NIST CAVP SP 800-135 TLS 1.2
// KDF vectors, as OpenSSL's test suite carries them
// (test/recipes/30-test_evp_data/evpkdf_tls12_prf.txt, "TLS12 PRF tests
// (from NIST test vectors)").

const SHA256_SECRET: &str = "9bbe436ba940f017b17652849a71db35";
const SHA256_SEED: &str = "a0ba9f936cda311827a6f796ffd5198c";
const SHA256_OUTPUT: &str = concat!(
    "e3f229ba727be17b8d122620557cd453c2aab21d07c3d495329b52d4e61edb5a",
    "6b301791e90d35c9c9a46b4e14baf9af0fa022f7077def17abfd3797c0564bab",
    "4fbc91666e9def9b97fce34f796789baa48082d122ee42c5a72e5a5110fff701",
    "87347b66",
);

const SHA384_SECRET: &str = "b80b733d6ceefcdc71566ea48e5567df";
const SHA384_SEED: &str = "cd665cf6a8447dd6ff8b27555edb7465";
const SHA384_OUTPUT: &str = concat!(
    "7b0c18e9ced410ed1804f2cfa34a336a1c14dffb4900bb5fd7942107e81c83cd",
    "e9ca0faa60be9fe34f82b1233c9146a0e534cb400fed2700884f9dc236f80edd",
    "8bfa961144c9e8d792eca722a7b32fc3d416d473ebc2c5fd4abfdad05d918425",
    "9b5bf8cd4d90fa0d31e2dec479e4f1a26066f2eea9a69236a3e52655c9e9aee6",
    "91c8f3a26854308d5eaa3be85e0990703d73e56f",
);

const NIST_PREMASTER: &str = concat!(
    "f8938ecc9edebc5030c0c6a441e213cd24e6f770a50dda07876f8d55da062bca",
    "db386b411fd4fe4313a604fce6c17fbc",
);
const NIST_CLIENT_RANDOM: &str = "36c129d01a3200894b9179faac589d9835d58775f9b5ea3587cb8fd0364cae8c";
const NIST_SERVER_RANDOM: &str = "f6c9575ed7ddd73e1f7d16eca115415812a43c2b747daaaae043abfb50053fce";
const NIST_MASTER: &str = concat!(
    "202c88c00f84a17a20027079604787461176455539e705be730890602c289a50",
    "01e34eeb3a043e5d52a65e66125188bf",
);
const NIST_KB_SERVER_RANDOM: &str = "ae6c806f8ad4d80784549dff28a4b58fd837681a51d928c3e30ee5ff14f39868";
const NIST_KB_CLIENT_RANDOM: &str = "62e1fd91f23f558a605f28478c58cf72637b89784d959df7e946d3f07bd1b616";
const NIST_KEY_BLOCK: &str = concat!(
    "d06139889fffac1e3a71865f504aa5d0d2a2e89506c6f2279b670c3e1b74f531",
    "016a2530c51a3a0f7e1d6590d0f0566b2f387f8d11fd4f731cdd572d2eae927f",
    "6f2f81410b25e6960be68985add6c38445ad9f8c64bf8068bf9a6679485d966f",
    "1ad6f68b43495b10a683755ea2b858d70ccac7ec8b053c6bd41ca299d4e51928",
);
