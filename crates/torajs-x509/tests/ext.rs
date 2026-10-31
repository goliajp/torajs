//! The extension decoders over hand-encoded values.

use torajs_x509::ext::{BasicConstraints, ExtendedKeyUsage, KeyUsage};
use torajs_x509::{Error, oid};

#[test]
fn basic_constraints() {
    let bc =
        |der: &[u8]| BasicConstraints::from_der(der).map(|b| (b.is_ca(), b.path_len_constraint()));
    // SEQUENCE {}: cA defaults to FALSE
    assert_eq!(bc(&[0x30, 0x00]), Ok((false, None)));
    // explicit cA FALSE, which DER omits, is accepted
    assert_eq!(bc(&[0x30, 0x03, 0x01, 0x01, 0x00]), Ok((false, None)));
    assert_eq!(bc(&[0x30, 0x03, 0x01, 0x01, 0xff]), Ok((true, None)));
    assert_eq!(
        bc(&[0x30, 0x07, 0x01, 0x01, 0xff, 0x02, 0x02, 0x01, 0x00]),
        Ok((true, Some(256)))
    );
    // pathLenConstraint without cA is kept
    assert_eq!(bc(&[0x30, 0x03, 0x02, 0x01, 0x03]), Ok((false, Some(3))));
    // negative path length
    assert_eq!(
        bc(&[0x30, 0x06, 0x01, 0x01, 0xff, 0x02, 0x01, 0xff]),
        Err(Error::BadDer)
    );
    // 2^64
    let mut big = vec![0x30, 0x0e, 0x01, 0x01, 0xff, 0x02, 0x09, 0x01];
    big.extend_from_slice(&[0; 8]);
    assert_eq!(bc(&big), Err(Error::BadDer));
    // a BER boolean, a third field, bytes after the sequence
    assert_eq!(bc(&[0x30, 0x03, 0x01, 0x01, 0x01]), Err(Error::BadDer));
    assert_eq!(
        bc(&[0x30, 0x08, 0x01, 0x01, 0xff, 0x02, 0x01, 0x00, 0x05, 0x00]),
        Err(Error::TrailingData)
    );
    assert_eq!(bc(&[0x30, 0x00, 0x00]), Err(Error::TrailingData));
    assert_eq!(bc(&[]), Err(Error::BadDer));
}

#[test]
fn key_usage() {
    let ku = |der: &[u8]| KeyUsage::from_der(der);
    // ISRG Root X1: keyCertSign, cRLSign
    let k = ku(&[0x03, 0x02, 0x01, 0x06]).unwrap();
    assert!(k.key_cert_sign() && k.is_set(6));
    assert!(!k.digital_signature());
    assert_eq!((0..9).filter(|&b| k.is_set(b)).count(), 2);
    // digitalSignature only
    let k = ku(&[0x03, 0x02, 0x07, 0x80]).unwrap();
    assert!(k.digital_signature() && !k.key_cert_sign());
    // decipherOnly (bit 8) in the second byte
    let k = ku(&[0x03, 0x03, 0x07, 0x00, 0x80]).unwrap();
    assert!(k.is_set(8));
    assert_eq!((0..8).filter(|&b| k.is_set(b)).count(), 0);
    assert!(!k.is_set(9) && !k.is_set(200));
    // an empty bit string is accepted with no bit set
    let k = ku(&[0x03, 0x01, 0x00]).unwrap();
    assert_eq!((0..9).filter(|&b| k.is_set(b)).count(), 0);
    // non-zero unused bits, an OCTET STRING, trailing bytes
    assert_eq!(ku(&[0x03, 0x02, 0x01, 0x07]), Err(Error::BadDer));
    assert_eq!(ku(&[0x04, 0x01, 0x80]), Err(Error::BadDer));
    assert_eq!(
        ku(&[0x03, 0x02, 0x07, 0x80, 0x00]),
        Err(Error::TrailingData)
    );
    assert_eq!(KeyUsage::DIGITAL_SIGNATURE, 0);
    assert_eq!(KeyUsage::KEY_CERT_SIGN, 5);
}

fn eku_der(purposes: &[&[u8]]) -> Vec<u8> {
    let mut body = Vec::new();
    for p in purposes {
        body.extend_from_slice(&[0x06, u8::try_from(p.len()).unwrap()]);
        body.extend_from_slice(p);
    }
    let mut der = vec![0x30, u8::try_from(body.len()).unwrap()];
    der.extend_from_slice(&body);
    der
}

#[test]
fn extended_key_usage() {
    let client_auth: &[u8] = &[0x2b, 0x06, 0x01, 0x05, 0x05, 0x07, 0x03, 0x02];
    let der = eku_der(&[client_auth, oid::KP_SERVER_AUTH]);
    let eku = ExtendedKeyUsage::from_der(&der).unwrap();
    assert!(eku.server_auth());
    assert_eq!(
        eku.purposes().collect::<Vec<_>>(),
        [client_auth, oid::KP_SERVER_AUTH]
    );

    let der = eku_der(&[client_auth]);
    assert!(!ExtendedKeyUsage::from_der(&der).unwrap().server_auth());

    // anyExtendedKeyUsage is listed but is not serverAuth
    let der = eku_der(&[oid::ANY_EXTENDED_KEY_USAGE]);
    let eku = ExtendedKeyUsage::from_der(&der).unwrap();
    assert!(eku.contains(oid::ANY_EXTENDED_KEY_USAGE));
    assert!(!eku.server_auth());

    assert_eq!(
        ExtendedKeyUsage::from_der(&[0x30, 0x00]),
        Err(Error::EmptyEkuExtension)
    );
    // an element that is not an OBJECT IDENTIFIER, a malformed one
    assert_eq!(
        ExtendedKeyUsage::from_der(&[0x30, 0x03, 0x02, 0x01, 0x01]),
        Err(Error::BadDer)
    );
    assert_eq!(
        ExtendedKeyUsage::from_der(&[0x30, 0x03, 0x06, 0x01, 0x80]),
        Err(Error::BadDer)
    );
    let mut trailing = eku_der(&[client_auth]);
    trailing.push(0);
    assert_eq!(
        ExtendedKeyUsage::from_der(&trailing),
        Err(Error::TrailingData)
    );
}
