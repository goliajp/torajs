//! The DER restrictions of X.690 §10 and §11, accepted and rejected forms.

use torajs_x509::Error;
use torajs_x509::der::{BitString, Reader, Tag};

fn one<'a, R>(
    input: &'a [u8],
    f: impl FnOnce(&mut Reader<'a>) -> Result<R, Error>,
) -> Result<R, Error> {
    Reader::read_all(input, f)
}

fn octets(input: &[u8]) -> Result<&[u8], Error> {
    Reader::read_all(input, |r| r.read_octet_string())
}

#[test]
fn short_and_long_lengths() {
    assert_eq!(octets(&[0x04, 0x00]), Ok(&[][..]));
    assert_eq!(octets(&[0x04, 0x02, 0xaa, 0xbb]), Ok(&[0xaa, 0xbb][..]));

    let mut long = vec![0x04, 0x81, 0x80];
    long.extend_from_slice(&[0x11; 0x80]);
    assert_eq!(octets(&long).map(<[u8]>::len), Ok(0x80));

    let mut two = vec![0x04, 0x82, 0x01, 0x00];
    two.extend_from_slice(&[0x22; 0x100]);
    assert_eq!(octets(&two).map(<[u8]>::len), Ok(0x100));
}

#[test]
fn rejects_indefinite_length() {
    assert_eq!(octets(&[0x04, 0x80, 0x00, 0x00]), Err(Error::BadDer));
    assert_eq!(
        one(&[0x30, 0x80, 0x05, 0x00, 0x00, 0x00], |r| r
            .read_sequence(|r| r.read_null())),
        Err(Error::BadDer)
    );
}

#[test]
fn rejects_non_minimal_length() {
    let mut a = vec![0x04, 0x81, 0x7f];
    a.extend_from_slice(&[0; 0x7f]);
    assert_eq!(octets(&a), Err(Error::BadDer));

    let mut b = vec![0x04, 0x82, 0x00, 0x80];
    b.extend_from_slice(&[0; 0x80]);
    assert_eq!(octets(&b), Err(Error::BadDer));

    assert_eq!(octets(&[0x04, 0x81, 0x00]), Err(Error::BadDer));
}

#[test]
fn rejects_lengths_past_input_or_over_four_octets() {
    assert_eq!(octets(&[0x04, 0x03, 0x01, 0x02]), Err(Error::BadDer));
    assert_eq!(octets(&[0x04, 0x82, 0x01]), Err(Error::BadDer));
    assert_eq!(
        octets(&[0x04, 0x84, 0x7f, 0xff, 0xff, 0xff]),
        Err(Error::BadDer)
    );
    assert_eq!(octets(&[0x04, 0x85, 0x01, 0, 0, 0, 0]), Err(Error::BadDer));
    assert_eq!(octets(&[0x04]), Err(Error::BadDer));
    assert_eq!(octets(&[]), Err(Error::BadDer));
}

#[test]
fn rejects_high_tag_number_and_wrong_tag() {
    assert_eq!(
        one(&[0x1f, 0x21, 0x00], |r| r.read_tlv().map(|_| ())),
        Err(Error::BadDer)
    );
    assert_eq!(
        one(&[0xbf, 0x21, 0x00], |r| r.read_tlv().map(|_| ())),
        Err(Error::BadDer)
    );
    assert_eq!(octets(&[0x05, 0x00]), Err(Error::BadDer));
}

#[test]
fn trailing_data() {
    assert_eq!(octets(&[0x04, 0x00, 0x00]), Err(Error::TrailingData));
    assert_eq!(
        one(&[0x30, 0x03, 0x05, 0x00, 0x00], |r| r
            .read_sequence(|r| r.read_null())),
        Err(Error::TrailingData)
    );
}

fn integer(input: &[u8]) -> Result<&[u8], Error> {
    Reader::read_all(input, |r| r.read_nonnegative_integer())
}

fn small(input: &[u8]) -> Result<u64, Error> {
    Reader::read_all(input, |r| r.read_u64())
}

#[test]
fn integers() {
    assert_eq!(integer(&[0x02, 0x01, 0x00]), Ok(&[0x00][..]));
    assert_eq!(integer(&[0x02, 0x01, 0x7f]), Ok(&[0x7f][..]));
    assert_eq!(integer(&[0x02, 0x02, 0x00, 0x80]), Ok(&[0x80][..]));
    assert_eq!(integer(&[0x02, 0x02, 0x01, 0x00]), Ok(&[0x01, 0x00][..]));
    assert_eq!(small(&[0x02, 0x01, 0x00]), Ok(0));
    assert_eq!(small(&[0x02, 0x02, 0x00, 0xff]), Ok(255));
    let max = [
        0x02, 0x09, 0x00, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff,
    ];
    assert_eq!(small(&max), Ok(u64::MAX));
    let over = [0x02, 0x09, 0x01, 0, 0, 0, 0, 0, 0, 0, 0];
    assert_eq!(small(&over), Err(Error::BadDer));
}

#[test]
fn rejects_negative_empty_and_padded_integers() {
    assert_eq!(integer(&[0x02, 0x00]), Err(Error::BadDer));
    assert_eq!(integer(&[0x02, 0x01, 0x80]), Err(Error::BadDer));
    assert_eq!(integer(&[0x02, 0x01, 0xff]), Err(Error::BadDer));
    assert_eq!(integer(&[0x02, 0x02, 0xff, 0x80]), Err(Error::BadDer));
    assert_eq!(integer(&[0x02, 0x02, 0x00, 0x7f]), Err(Error::BadDer));
    assert_eq!(integer(&[0x02, 0x02, 0x00, 0x00]), Err(Error::BadDer));
    assert_eq!(integer(&[0x02, 0x03, 0x00, 0x00, 0x80]), Err(Error::BadDer));
}

#[test]
fn booleans() {
    let b = |input: &[u8]| Reader::read_all(input, |r| r.read_bool());
    assert_eq!(b(&[0x01, 0x01, 0x00]), Ok(false));
    assert_eq!(b(&[0x01, 0x01, 0xff]), Ok(true));
    assert_eq!(b(&[0x01, 0x01, 0x01]), Err(Error::BadDer));
    assert_eq!(b(&[0x01, 0x00]), Err(Error::BadDer));
    assert_eq!(b(&[0x01, 0x02, 0xff, 0xff]), Err(Error::BadDer));
}

#[test]
fn null() {
    assert_eq!(one(&[0x05, 0x00], |r| r.read_null()), Ok(()));
    assert_eq!(
        one(&[0x05, 0x01, 0x00], |r| r.read_null()),
        Err(Error::BadDer)
    );
}

fn bits(input: &[u8]) -> Result<BitString<'_>, Error> {
    Reader::read_all(input, |r| r.read_bit_string())
}

fn bytes(input: &[u8]) -> Result<&[u8], Error> {
    Reader::read_all(input, |r| r.read_bit_string_bytes())
}

fn oid(input: &[u8]) -> Result<&[u8], Error> {
    Reader::read_all(input, |r| r.read_oid())
}

#[test]
fn bit_strings() {
    let s = bits(&[0x03, 0x02, 0x07, 0x80]).unwrap();
    assert_eq!((s.unused_bits(), s.bytes()), (7, &[0x80][..]));
    let s = bits(&[0x03, 0x01, 0x00]).unwrap();
    assert_eq!((s.unused_bits(), s.bytes()), (0, &[][..]));
    assert_eq!(
        bytes(&[0x03, 0x03, 0x00, 0xab, 0xcd]),
        Ok(&[0xab, 0xcd][..])
    );

    // unused bit set in the last byte
    assert_eq!(bits(&[0x03, 0x02, 0x01, 0x01]), Err(Error::BadDer));
    assert_eq!(bits(&[0x03, 0x02, 0x07, 0x40]), Err(Error::BadDer));
    // unused count above 7, or non-zero on an empty string
    assert_eq!(bits(&[0x03, 0x02, 0x08, 0x00]), Err(Error::BadDer));
    assert_eq!(bits(&[0x03, 0x01, 0x01]), Err(Error::BadDer));
    // missing unused count
    assert_eq!(bits(&[0x03, 0x00]), Err(Error::BadDer));
    // whole bytes only
    assert_eq!(bytes(&[0x03, 0x02, 0x01, 0x02]), Err(Error::BadDer));
}

#[test]
fn oids() {
    // 1.2.840.113549.1.1.11 sha256WithRSAEncryption
    let rsa = [
        0x06, 0x09, 0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x01, 0x01, 0x0b,
    ];
    assert_eq!(oid(&rsa), Ok(&rsa[2..]));
    assert_eq!(oid(&[0x06, 0x00]), Err(Error::BadDer));
    assert_eq!(oid(&[0x06, 0x02, 0x2a, 0x86]), Err(Error::BadDer));
    assert_eq!(oid(&[0x06, 0x03, 0x2a, 0x80, 0x01]), Err(Error::BadDer));
    assert_eq!(oid(&[0x06, 0x02, 0x80, 0x01]), Err(Error::BadDer));
}

#[test]
fn context_tags_and_optional_fields() {
    // SEQUENCE { [0] EXPLICIT INTEGER 2, [1] IMPLICIT OCTET STRING 0xaa }
    let input = [0x30, 0x08, 0xa0, 0x03, 0x02, 0x01, 0x02, 0x81, 0x01, 0xaa];
    let parsed = one(&input, |r| {
        r.read_sequence(|r| {
            let v = r.read_optional_explicit(0, |r| r.read_u64())?;
            let missing = r.read_optional_explicit(3, |r| r.read_u64())?;
            let implicit = r.read_optional(Tag::context_primitive(1))?;
            let absent = r.read_optional(Tag::context_primitive(2))?;
            Ok((v, missing, implicit, absent))
        })
    });
    assert_eq!(parsed, Ok((Some(2), None, Some(&[0xaa][..]), None)));

    // an explicit wrapper holding two values
    let two = [0xa0, 0x06, 0x02, 0x01, 0x02, 0x02, 0x01, 0x03];
    assert_eq!(
        one(&two, |r| r.read_explicit(0, |r| r.read_u64())),
        Err(Error::TrailingData)
    );
    assert_eq!(Tag::context_constructed(3).as_u8(), 0xa3);
    assert_eq!(Tag::context_primitive(2).as_u8(), 0x82);
}

#[test]
fn sets_peek_and_encoded() {
    let input = [0x31, 0x03, 0x02, 0x01, 0x09];
    let mut r = Reader::new(&input);
    assert!(r.peek(Tag::SET));
    assert!(!r.peek(Tag::SEQUENCE));
    let (value, encoding) = r.read_encoded(Tag::SET).unwrap();
    assert_eq!((value, encoding), (&input[2..], &input[..]));
    assert!(r.is_empty());
    assert!(!r.peek(Tag::SET));
    assert_eq!(r.read_optional(Tag::SET), Ok(None));
    assert_eq!(one(&input, |r| r.read_set(|r| r.read_u64())), Ok(9));
}

#[test]
fn error_display() {
    assert_eq!(Error::BadDer.to_string(), "invalid DER encoding");
    assert_eq!(Error::BadDerTime.to_string(), "invalid DER time value");
    assert_eq!(
        Error::TrailingData.to_string(),
        "trailing data after a DER value"
    );
    let e: &dyn core::error::Error = &Error::BadDer;
    assert!(e.source().is_none());
}
