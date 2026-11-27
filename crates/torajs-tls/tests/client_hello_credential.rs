//! The `ClientHello` of a client with a credential: the message of one
//! without, and one more draw from the entropy source.

mod common;

use common::Script;
use torajs_tls::client::{ClientConfig, ClientHello, DnsName};
use torajs_tls::{Credential, Error, SigningKey};

fn trace_config() -> ClientConfig<'static> {
    ClientConfig::new().with_server_name(DnsName::new("server").unwrap())
}

#[test]
fn a_credential_draws_a_seed_after_the_hello_and_leaves_the_message_alone() {
    let key = SigningKey::from_pkcs8_der(include_bytes!("data/client/p256.key.der")).unwrap();
    let chain: [&[u8]; 1] = [include_bytes!("data/client/p256.crt.der")];
    let credential = Credential::new(&chain, &key).unwrap();
    for compat in [false, true] {
        let config = trace_config().with_middlebox_compatibility(compat);
        let mut plain = Script::new(&[&[0x33; 128], &[0x44; 32]]);
        let without = ClientHello::new(config, &mut plain).unwrap();
        let mut entropy = Script::new(&[&[0x33; 128], &[0x44; 32]]);
        let with = ClientHello::with_credential(config, credential, &mut entropy).unwrap();
        // the draws of `new`, then the seed
        let mut draws = plain.requests.clone();
        draws.push(32);
        assert_eq!(entropy.requests, draws);

        let (mut a, mut b) = ([0u8; 512], [0u8; 512]);
        let len = without.encode(&mut a).unwrap();
        assert_eq!(with.encode(&mut b), Ok(len));
        assert_eq!(a, b);
        assert!(!format!("{with:?}").contains("44"));

        // the seed's draw failing fails the hello
        let mut entropy = Script::new(&[&[0x33; 160]]);
        entropy.fail_at = Some(plain.requests.len());
        let err = ClientHello::with_credential(config, credential, &mut entropy).unwrap_err();
        assert_eq!(err, Error::EntropyFailed);
    }
}
