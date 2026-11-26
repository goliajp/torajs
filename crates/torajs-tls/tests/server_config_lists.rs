//! The lists a `ServerConfig` and a `Credential` take: ALPN protocols,
//! cipher suites, groups and signing schemes must each be usable.

#[path = "common/server.rs"]
mod server;

use server::{Kind, chain, key};
use torajs_tls::server::{Credential, ServerConfig};
use torajs_tls::{CipherSuite, Error, NamedGroup, SignatureScheme};

#[test]
fn lists_must_be_usable() {
    config_lists_must_be_usable();
    credential_lists_must_be_usable();
}

fn config_lists_must_be_usable() {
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
}

fn credential_lists_must_be_usable() {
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
