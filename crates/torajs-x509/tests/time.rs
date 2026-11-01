//! RFC 5280 §4.1.2.5 time forms and their boundaries.

use torajs_x509::der::Reader;
use torajs_x509::{Error, UnixTime};

fn utc(s: &str) -> Result<u64, Error> {
    UnixTime::from_utc_time(s.as_bytes()).map(UnixTime::as_secs)
}

fn gen_time(s: &str) -> Result<u64, Error> {
    UnixTime::from_generalized_time(s.as_bytes()).map(UnixTime::as_secs)
}

// expected values from `date -u -j -f "%Y-%m-%d %H:%M:%S" <time> +%s`
#[test]
fn utc_time_century_pivot() {
    assert_eq!(utc("490101000000Z"), Ok(2_493_072_000));
    // 1950 is before the epoch, so it parses as a date and is then refused
    assert_eq!(utc("500101000000Z"), Err(Error::BadDerTime));
    assert_eq!(utc("691231235959Z"), Err(Error::BadDerTime));
    assert_eq!(utc("700101000000Z"), Ok(0));
    assert_eq!(utc("991231235959Z"), Ok(946_684_799));
    assert_eq!(utc("000101000000Z"), Ok(946_684_800));
    assert_eq!(utc("150604110438Z"), Ok(1_433_415_878));
}

#[test]
fn utc_time_pivot_matches_generalized_time() {
    // read as 2050, `50` would succeed like the GeneralizedTime below; it
    // fails because it is 1950, before the epoch
    assert!(gen_time("20500101000000Z").is_ok());
    assert_eq!(utc("500101000000Z"), gen_time("19500101000000Z"));
    assert_eq!(utc("700101000000Z"), gen_time("19700101000000Z"));
    assert_eq!(utc("990101000000Z"), gen_time("19990101000000Z"));
    assert_eq!(utc("000101000000Z"), gen_time("20000101000000Z"));
    assert_eq!(utc("490101000000Z"), gen_time("20490101000000Z"));
}

#[test]
fn generalized_time() {
    assert_eq!(gen_time("20500101000000Z"), Ok(2_524_608_000));
    assert_eq!(gen_time("20350604110438Z"), Ok(2_064_567_878));
    assert_eq!(gen_time("99991231235959Z"), Ok(253_402_300_799));
    assert_eq!(gen_time("19691231235959Z"), Err(Error::BadDerTime));
    assert_eq!(gen_time("00000101000000Z"), Err(Error::BadDerTime));
}

#[test]
fn rejects_wrong_shapes() {
    // missing Z, local time, offsets
    assert_eq!(utc("490101000000"), Err(Error::BadDerTime));
    assert_eq!(gen_time("20500101000000"), Err(Error::BadDerTime));
    assert_eq!(utc("4901010000000"), Err(Error::BadDerTime));
    assert_eq!(gen_time("20500101000000+0000"), Err(Error::BadDerTime));
    // missing seconds
    assert_eq!(utc("4901010000Z"), Err(Error::BadDerTime));
    assert_eq!(gen_time("205001010000Z"), Err(Error::BadDerTime));
    // fractional seconds
    assert_eq!(gen_time("20500101000000.5Z"), Err(Error::BadDerTime));
    assert_eq!(gen_time("20500101000000.0Z"), Err(Error::BadDerTime));
    // non-digits
    assert_eq!(utc("49010100000aZ"), Err(Error::BadDerTime));
    assert_eq!(utc(" 90101000000Z"), Err(Error::BadDerTime));
    assert_eq!(gen_time("2050-1010000000Z"), Err(Error::BadDerTime));
    // a UTCTime body where a GeneralizedTime is expected and the reverse
    assert_eq!(gen_time("490101000000Z"), Err(Error::BadDerTime));
    assert_eq!(utc("20500101000000Z"), Err(Error::BadDerTime));
    assert_eq!(utc(""), Err(Error::BadDerTime));
    assert_eq!(gen_time("Z"), Err(Error::BadDerTime));
}

#[test]
fn field_ranges() {
    assert_eq!(gen_time("20501301000000Z"), Err(Error::BadDerTime));
    assert_eq!(gen_time("20500001000000Z"), Err(Error::BadDerTime));
    assert_eq!(gen_time("20500100000000Z"), Err(Error::BadDerTime));
    assert_eq!(gen_time("20500132000000Z"), Err(Error::BadDerTime));
    assert_eq!(gen_time("20500431000000Z"), Err(Error::BadDerTime));
    assert!(gen_time("20500430000000Z").is_ok());
    assert_eq!(gen_time("20500101240000Z"), Err(Error::BadDerTime));
    assert_eq!(gen_time("20500101006000Z"), Err(Error::BadDerTime));
    // leap second
    assert_eq!(gen_time("20161231235960Z"), Err(Error::BadDerTime));
    assert_eq!(gen_time("20500101235959Z"), Ok(2_524_608_000 + 86_399));
}

#[test]
fn leap_years() {
    assert_eq!(utc("000229123456Z"), Ok(951_827_696));
    assert_eq!(gen_time("20000229123456Z"), Ok(951_827_696));
    assert_eq!(gen_time("20240229000000Z").map(|s| s % 86_400), Ok(0));
    assert_eq!(gen_time("20230229000000Z"), Err(Error::BadDerTime));
    assert_eq!(gen_time("21000229000000Z"), Err(Error::BadDerTime));
    assert_eq!(utc("010229000000Z"), Err(Error::BadDerTime));
    // 2000-03-01 is the day after 2000-02-29
    assert_eq!(
        gen_time("20000301000000Z"),
        Ok(951_827_696 - 12 * 3600 - 34 * 60 - 56 + 86_400)
    );
}

#[test]
fn unix_time_value() {
    let t = UnixTime::from_secs(42);
    assert_eq!(t.as_secs(), 42);
    assert!(UnixTime::from_secs(1) < UnixTime::from_secs(2));
}

#[test]
fn reader_time_tags() {
    let mut utc_tlv = vec![0x17, 0x0d];
    utc_tlv.extend_from_slice(b"490101000000Z");
    let mut gen_tlv = vec![0x18, 0x0f];
    gen_tlv.extend_from_slice(b"20500101000000Z");
    let read = |input: &[u8]| Reader::read_all(input, |r| r.read_time());
    assert_eq!(read(&utc_tlv), Ok(UnixTime::from_secs(2_493_072_000)));
    assert_eq!(read(&gen_tlv), Ok(UnixTime::from_secs(2_524_608_000)));
    // the time in an OCTET STRING is not a time
    let mut octets = vec![0x04, 0x0d];
    octets.extend_from_slice(b"490101000000Z");
    assert_eq!(read(&octets), Err(Error::BadDer));
    // a GeneralizedTime body under the UTCTime tag
    let mut swapped = vec![0x17, 0x0f];
    swapped.extend_from_slice(b"20500101000000Z");
    assert_eq!(read(&swapped), Err(Error::BadDerTime));
}
