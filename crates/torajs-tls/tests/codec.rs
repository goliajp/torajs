//! The presentation-language codec (RFC 8446 §3).

use torajs_tls::Error;
use torajs_tls::codec::{Reader, Writer};

#[test]
fn integers_are_big_endian() {
    let input = [0xab, 0x01, 0x02, 0x0a, 0x0b, 0x0c, 0xff];
    let mut r = Reader::new(&input);
    assert_eq!(r.read_u8(), Ok(0xab));
    assert_eq!(r.read_u16(), Ok(0x0102));
    assert_eq!(r.read_u24(), Ok(0x0a0b0c));
    assert_eq!(r.remaining(), 1);
    assert_eq!(r.clone().finish(), Err(Error::DecodeError));
    assert_eq!(r.read_array::<1>(), Ok(&[0xff]));
    assert!(r.is_empty());
    assert_eq!(r.finish(), Ok(()));
}

#[test]
fn short_reads_fail_and_leave_the_cursor() {
    let mut r = Reader::new(&[1, 2]);
    assert_eq!(r.read_u24(), Err(Error::DecodeError));
    assert_eq!(r.read_bytes(3), Err(Error::DecodeError));
    assert_eq!(r.read_array::<3>(), Err(Error::DecodeError));
    assert_eq!(r.remaining(), 2);
    assert_eq!(r.read_u16(), Ok(0x0102));
    assert_eq!(r.read_u8(), Err(Error::DecodeError));
    assert_eq!(r.read_u8_prefixed(), Err(Error::DecodeError));
    assert_eq!(Error::DecodeError.alert().map(u8::from), Some(50));
}

#[test]
fn prefixed_vectors_of_each_width() {
    let input = [
        2, b'h', b'2', // <0..2^8-1>
        0, 0, // empty <0..2^16-1>
        0, 0, 3, 7, 8, 9, // <0..2^24-1>
    ];
    let mut r = Reader::new(&input);
    assert_eq!(r.read_u8_prefixed(), Ok(&b"h2"[..]));
    assert_eq!(r.read_u16_prefixed(), Ok(&[][..]));
    assert_eq!(r.read_u24_prefixed(), Ok(&[7, 8, 9][..]));
    r.finish().unwrap();
}

#[test]
fn a_prefix_past_the_end_is_a_decode_error() {
    let cases: [(&[u8], u8); 4] = [
        (&[3, 1, 2], 1),
        (&[0, 3, 1, 2], 2),
        (&[0, 0, 3, 1, 2], 3),
        (&[0, 0], 3),
    ];
    for (input, width) in cases {
        let mut r = Reader::new(input);
        let got = match width {
            1 => r.read_u8_prefixed(),
            2 => r.read_u16_prefixed(),
            _ => r.read_u24_prefixed(),
        };
        assert_eq!(got, Err(Error::DecodeError), "{input:?}");
        assert_eq!(r.remaining(), input.len(), "cursor moved on {input:?}");
    }
}

#[test]
fn writer_round_trips_nested_vectors() {
    let mut buf = [0u8; 32];
    let mut w = Writer::new(&mut buf);
    assert!(w.is_empty());
    w.put_u8(0x16).unwrap();
    w.put_u24(0x01_0203).unwrap();
    w.put_u16_prefixed(|w| {
        w.put_u8_prefixed(|w| w.put_bytes(b"abc"))?;
        w.put_u24_prefixed(|w| w.put_u16(0xbeef))
    })
    .unwrap();
    assert_eq!(
        w.written(),
        &[
            0x16, 1, 2, 3, 0, 9, 3, b'a', b'b', b'c', 0, 0, 2, 0xbe, 0xef
        ]
    );
    assert_eq!(w.len(), 15);

    let mut r = Reader::new(w.written());
    assert_eq!(r.read_u8(), Ok(0x16));
    assert_eq!(r.read_u24(), Ok(0x01_0203));
    let mut inner = Reader::new(r.read_u16_prefixed().unwrap());
    assert_eq!(inner.read_u8_prefixed(), Ok(&b"abc"[..]));
    assert_eq!(inner.read_u24_prefixed(), Ok(&[0xbe, 0xef][..]));
    inner.finish().unwrap();
    r.finish().unwrap();
}

#[test]
fn writer_errors_roll_back() {
    let mut buf = [0u8; 300];
    let mut w = Writer::new(&mut buf);
    w.put_u8(1).unwrap();
    // 256 bytes do not fit a one-byte prefix
    assert_eq!(
        w.put_u8_prefixed(|w| w.put_bytes(&[7; 256])),
        Err(Error::MessageTooLong)
    );
    assert_eq!(w.written(), &[1]);
    w.put_u8_prefixed(|w| w.put_bytes(&[7; 255])).unwrap();
    assert_eq!(w.len(), 1 + 1 + 255);
    // the body's own error comes back, and its partial output is dropped
    assert_eq!(
        w.put_u16_prefixed(|w| {
            w.put_u8(9)?;
            w.put_bytes(&[0; 100])
        }),
        Err(Error::BufferTooSmall)
    );
    assert_eq!(w.len(), 257);
    assert_eq!(w.put_u24(1 << 24), Err(Error::MessageTooLong));
    assert_eq!(w.put_bytes(&[0; 44]), Err(Error::BufferTooSmall));
    assert_eq!(w.len(), 257);
    w.put_bytes(&[0; 43]).unwrap();
    assert_eq!(w.put_u8(0), Err(Error::BufferTooSmall));
    assert_eq!(Error::MessageTooLong.alert().map(u8::from), Some(80));
}

#[test]
fn a_u16_vector_holds_up_to_65535_bytes() {
    let mut buf = vec![0u8; 70_000];
    let mut w = Writer::new(&mut buf);
    w.put_u16_prefixed(|w| w.put_bytes(&[1; 65_535])).unwrap();
    assert_eq!(w.written()[..2], [0xff, 0xff]);
    let mut w = Writer::new(&mut buf);
    assert_eq!(
        w.put_u16_prefixed(|w| w.put_bytes(&[1; 65_536])),
        Err(Error::MessageTooLong)
    );
    assert!(w.is_empty());
}
