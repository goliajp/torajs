//! What a server is made with: `SigningKey` from PKCS #8, the checks of
//! `Credential` and `ServerConfig`, and the refusals of `Connection::new`.

#[path = "common/server.rs"]
mod server;

use server::{
    Buffers, CA, CPU, Counter, Kind, NOW, P256_CERT, P256_KEY, P384_CERT, RSA_CERT, RSA_KEY, chain,
    client_config, key, pump,
};
use torajs_crypto::rand::{EntropyError, EntropySource};
use torajs_tls::client::{self, ClientHello, ServerCheck};
use torajs_tls::server::{
    ClientCheck, Connection, Credential, NoClientAuth, ServerConfig, SigningKey,
};
use torajs_tls::{CipherSuite, Error, MIN_BUFFER_LEN, NamedGroup, Rejection, SignatureScheme};
use torajs_x509::{Cert, TrustAnchor, UnixTime, Verifier};

#[test]
fn keys_and_their_schemes() {
    let schemes = |kind| key(kind).schemes().collect::<Vec<_>>();
    assert_eq!(schemes(Kind::P256), [SignatureScheme::EcdsaSecp256r1Sha256]);
    assert_eq!(schemes(Kind::P384), [SignatureScheme::EcdsaSecp384r1Sha384]);
    assert_eq!(
        schemes(Kind::Rsa),
        [
            SignatureScheme::RsaPssRsaeSha256,
            SignatureScheme::RsaPssRsaeSha384,
            SignatureScheme::RsaPssRsaeSha512,
        ]
    );
    assert!(format!("{:?}", key(Kind::Rsa)).contains("RSA"));
    // not DER, a certificate, a key cut short, RSA keys under 2048 bits
    for der in [
        &b"\x30\x00"[..],
        P256_CERT,
        &P256_KEY[..P256_KEY.len() - 1],
        &RSA_KEY[..100],
        include_bytes!("data/server/rsa1024.key.der"),
        include_bytes!("data/server/rsa2047.key.der"),
    ] {
        assert_eq!(
            SigningKey::from_pkcs8_der(der).err(),
            Some(Error::InvalidConfig)
        );
    }
}

#[test]
fn a_credential_needs_a_chain_that_fits_its_key() {
    let p256 = key(Kind::P256);
    assert!(Credential::new(chain(Kind::P256), p256).is_ok());
    assert!(ServerConfig::new(chain(Kind::P256), p256).is_ok());
    let refused: [&[&[u8]]; 5] = [
        &[],
        &[b""],
        &[b"\x30\x00"],
        // the end-entity certificate of another key
        &[RSA_CERT],
        &[P384_CERT],
    ];
    for chain in refused {
        assert_eq!(
            Credential::new(chain, p256).err(),
            Some(Error::InvalidConfig)
        );
        assert_eq!(
            ServerConfig::new(chain, p256).err(),
            Some(Error::InvalidConfig)
        );
    }
    // the root first: its key is not the server's
    assert_eq!(
        Credential::new(&[CA, P256_CERT], p256).err(),
        Some(Error::InvalidConfig)
    );
    assert_eq!(
        Credential::new(&[P256_CERT], key(Kind::Rsa)).err(),
        Some(Error::InvalidConfig)
    );
}

#[test]
fn a_credential_needs_a_key_usage_that_signs() {
    // the same certificate with its key usage turned from digitalSignature
    // to keyAgreement; the signature no longer matches, which a credential
    // does not check
    let ds = [0x03, 0x02, 0x07, 0x80];
    let at = P256_CERT.windows(4).position(|w| w == ds).unwrap();
    let mut cert = P256_CERT.to_vec();
    cert[at..at + 4].copy_from_slice(&[0x03, 0x02, 0x03, 0x08]);
    let chain: &[&[u8]] = &[&cert];
    assert_eq!(
        Credential::new(chain, key(Kind::P256)).err(),
        Some(Error::InvalidConfig)
    );
}

#[test]
fn a_leaf_without_key_usage_signs() {
    // no key usage extension puts no limit on the key (RFC 5280 §4.2.1.3),
    // so a CertificateVerify may be made with it
    const LEAF: &[u8] = include_bytes!("data/server/noku.crt.der");
    const ROOT: &[u8] = include_bytes!("data/server/noku-ca.crt.der");
    let key = SigningKey::from_pkcs8_der(include_bytes!("data/server/noku.key.der")).unwrap();
    let signing: &'static SigningKey = Box::leak(Box::new(key));
    assert_eq!(Cert::parse(LEAF).unwrap().key_usage(), None);
    let chain: &'static [&'static [u8]] = &[LEAF];
    assert!(Credential::new(chain, signing).is_ok());
    let config = ServerConfig::new(chain, signing).unwrap();

    let anchors = Vec::leak(vec![TrustAnchor::from_cert_der(ROOT).unwrap()]);
    let hello = ClientHello::new(client_config(), &mut Counter(1)).unwrap();
    let check = ServerCheck::new(Verifier::new(anchors), NOW);
    let mut b = Buffers::new();
    let mut c =
        client::Connection::new(hello, check, CPU, &mut b.client_recv, &mut b.client_send).unwrap();
    let mut s = Connection::new(
        config,
        &mut Counter(2),
        CPU,
        &mut b.server_recv,
        &mut b.server_send,
    )
    .unwrap();
    pump(&mut c, &mut s).unwrap();
    assert!(!c.is_handshaking() && !s.is_handshaking());
    assert_eq!(s.credential_index(), Some(0));
    assert_eq!(
        c.peer_signature_scheme(),
        Some(SignatureScheme::EcdsaSecp256r1Sha256)
    );
}

#[test]
fn a_configuration_needs_a_credential() {
    assert_eq!(
        ServerConfig::from_credentials(&[]).err(),
        Some(Error::InvalidConfig)
    );
    let rsa = Credential::new(chain(Kind::Rsa), key(Kind::Rsa)).unwrap();
    let p256 = Credential::new(chain(Kind::P256), key(Kind::P256)).unwrap();
    let both = [p256, rsa];
    let config = ServerConfig::from_credentials(&both).unwrap();
    let chains: Vec<usize> = config.credentials().map(|c| c.chain().len()).collect();
    assert_eq!(chains, [2, 1]);
    let debug = format!("{config:?}");
    assert!(debug.contains("P-256") && debug.contains("RSA"));
    // the same credential twice is taken
    let twice = [rsa, rsa];
    assert!(ServerConfig::from_credentials(&twice).is_ok());
    let one = ServerConfig::new(chain(Kind::Rsa), key(Kind::Rsa)).unwrap();
    assert_eq!(one.credentials().count(), 1);
}

#[test]
fn lists_must_be_usable() {
    let config = ServerConfig::new(chain(Kind::P256), key(Kind::P256)).unwrap();
    assert_eq!(config.with_alpn(&[b""]).err(), Some(Error::InvalidConfig));
    assert_eq!(
        config.with_alpn(&[b"h2", b"h2"]).err(),
        Some(Error::InvalidConfig)
    );
    assert_eq!(
        config.with_alpn(&[&[b'x'; 256]]).err(),
        Some(Error::InvalidConfig)
    );
    assert_eq!(
        config.with_cipher_suites(&[]).err(),
        Some(Error::InvalidConfig)
    );
    assert_eq!(
        config
            .with_cipher_suites(&[CipherSuite::Aes128GcmSha256, CipherSuite::Aes128GcmSha256])
            .err(),
        Some(Error::InvalidConfig)
    );
    #[cfg(feature = "tls12")]
    assert_eq!(
        config
            .with_cipher_suites(&[CipherSuite::EcdheEcdsaAes128GcmSha256])
            .err(),
        Some(Error::InvalidConfig)
    );
    assert_eq!(config.with_groups(&[]).err(), Some(Error::InvalidConfig));
    let config = config.with_groups(&[NamedGroup::Secp384r1]).unwrap();
    assert_eq!(config.groups(), [NamedGroup::Secp384r1]);
    assert_eq!(config.cipher_suites(), CipherSuite::DEFAULT);
    assert!(config.alpn().is_empty());

    let credential = Credential::new(chain(Kind::P256), key(Kind::P256)).unwrap();
    assert_eq!(credential.signing_schemes(), SignatureScheme::DEFAULT);
    assert_eq!(credential.chain().len(), 2);
    assert_eq!(
        credential.with_signing_schemes(&[]).err(),
        Some(Error::InvalidConfig)
    );
    let pss = SignatureScheme::RsaPssRsaeSha384;
    let twice = [pss, pss];
    assert_eq!(
        credential.with_signing_schemes(&twice).err(),
        Some(Error::InvalidConfig)
    );
    // schemes the P-256 key does not sign with are taken: the list may
    // serve keys of every kind
    let once = [pss];
    let credential = credential.with_signing_schemes(&once).unwrap();
    assert_eq!(credential.signing_schemes(), once);
    assert!(format!("{credential:?}").contains("RsaPssRsaeSha384"));
}

#[test]
fn server_types_cross_threads() {
    fn send_sync<T: Send + Sync>() {}
    send_sync::<SigningKey>();
    send_sync::<Credential<'static>>();
    send_sync::<ServerConfig<'static>>();
    send_sync::<Connection<'static, 'static>>();
    send_sync::<Connection<'static, 'static, ClientCheck<'static, Verifier<'static>>>>();
    send_sync::<ClientCheck<'static, Verifier<'static>>>();
    send_sync::<NoClientAuth>();
    send_sync::<Rejection>();
}

#[test]
fn client_check_settings() {
    let now = UnixTime::from_secs(1_800_000_000);
    let check = ClientCheck::required(Verifier::new(&[]), now);
    assert!(check.is_required());
    assert!(!ClientCheck::optional(Verifier::new(&[]), now).is_required());
    assert_eq!(check.now(), now);
    assert_eq!(check.signature_schemes(), SignatureScheme::DEFAULT);
    assert_eq!(check.min_rsa_bits(), 1024);
    let invalid = Err(Error::InvalidConfig);
    assert_eq!(
        check.with_signature_schemes(&[]).map(|c| c.min_rsa_bits()),
        invalid
    );
    let twice = [
        SignatureScheme::EcdsaSecp256r1Sha256,
        SignatureScheme::EcdsaSecp256r1Sha256,
    ];
    assert_eq!(
        check
            .with_signature_schemes(&twice)
            .map(|c| c.min_rsa_bits()),
        invalid
    );
    // listed for certificates; a CertificateVerify made with it is
    // refused during the handshake
    let pkcs1 = [SignatureScheme::RsaPkcs1Sha256];
    let set = check.with_signature_schemes(&pkcs1).unwrap();
    assert_eq!(set.signature_schemes(), pkcs1);
    let schemes = [SignatureScheme::RsaPssRsaeSha256];
    let set = check.with_signature_schemes(&schemes).unwrap();
    assert_eq!(set.signature_schemes(), schemes);
    assert_eq!(check.with_min_rsa_bits(512).min_rsa_bits(), 1024);
    assert_eq!(check.with_min_rsa_bits(3072).min_rsa_bits(), 3072);
}

struct Broken;

impl EntropySource for Broken {
    fn fill(&mut self, _: &mut [u8]) -> Result<(), EntropyError> {
        Err(EntropyError)
    }
}

#[test]
fn connections_need_buffers_and_entropy() {
    let config = ServerConfig::new(chain(Kind::P256), key(Kind::P256)).unwrap();
    let (mut big, mut small) = (vec![0; MIN_BUFFER_LEN], vec![0; MIN_BUFFER_LEN - 1]);
    let err = Connection::new(config, &mut Counter(0), CPU, &mut small, &mut big).err();
    assert_eq!(err, Some(Error::BufferTooSmall));
    let (mut a, mut b) = (vec![0; MIN_BUFFER_LEN], vec![0; MIN_BUFFER_LEN]);
    let err = Connection::new(config, &mut Broken, CPU, &mut a, &mut b).err();
    assert_eq!(err, Some(Error::EntropyFailed));
    let conn = Connection::new(config, &mut Counter(0), CPU, &mut a, &mut b).unwrap();
    assert!(conn.is_handshaking() && conn.send_buf().is_empty());
    assert_eq!(conn.error(), None);
    assert!(format!("{conn:?}").contains("Hello"));
}

#[test]
fn client_check_certificate_authorities() {
    let now = UnixTime::from_secs(1_800_000_000);
    let one = [SignatureScheme::RsaPssRsaeSha256];
    let check = ClientCheck::required(Verifier::new(&[]), now)
        .with_signature_schemes(&one)
        .unwrap();
    assert!(check.certificate_authorities().is_empty());
    let names: [&[u8]; 2] = [&[0x30, 0x00], &[0x30, 0x01, 0x05]];
    let set = check.with_certificate_authorities(&names).unwrap();
    assert_eq!(set.certificate_authorities(), names);
    assert!(set.with_certificate_authorities(&[]).is_ok());
    let invalid = Err(Error::InvalidConfig);
    let empty_name: [&[u8]; 2] = [&[0x30, 0x00], &[]];
    assert_eq!(
        check
            .with_certificate_authorities(&empty_name)
            .map(|c| c.min_rsa_bits()),
        invalid
    );
    // signature_algorithms with one scheme takes 8 bytes of the
    // extension block, certificate_authorities 6 and 2 per name
    let longest = vec![0x30; 0xffff - 8 - 6 - 2];
    let fits = [&longest[..]];
    let set = check.with_certificate_authorities(&fits).unwrap();
    let too_long = vec![0x30; longest.len() + 1];
    assert_eq!(
        check
            .with_certificate_authorities(&[&too_long[..]])
            .map(|c| c.min_rsa_bits()),
        invalid
    );
    // a second scheme no longer fits beside the names, in either order
    let two = [
        SignatureScheme::RsaPssRsaeSha256,
        SignatureScheme::EcdsaSecp256r1Sha256,
    ];
    assert_eq!(
        set.with_signature_schemes(&two).map(|c| c.min_rsa_bits()),
        invalid
    );
    let wider = check.with_signature_schemes(&two).unwrap();
    assert_eq!(
        wider
            .with_certificate_authorities(&fits)
            .map(|c| c.min_rsa_bits()),
        invalid
    );
}
