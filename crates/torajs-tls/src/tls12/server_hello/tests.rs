extern crate std;

use std::vec;
use std::vec::Vec;

use super::{Offer12, read};
use crate::cipher_suite::CipherSuite;
use crate::error::Error;

const SUITES: &[CipherSuite] = &[
    CipherSuite::EcdheEcdsaAes128GcmSha256,
    CipherSuite::EcdheRsaAes256GcmSha384,
];
const ALPN: &[&[u8]] = &[b"h2", b"http/1.1"];
const SESSION_ID: [u8; 32] = [0x40; 32];

fn offer() -> Offer12<'static, 'static> {
    Offer12 {
        suites: SUITES,
        alpn: ALPN,
        sent_server_name: true,
        session_id: &SESSION_ID,
    }
}

struct Hello {
    version: u16,
    random: [u8; 32],
    session_id: Vec<u8>,
    suite: u16,
    compression: u8,
    exts: Option<Vec<(u16, Vec<u8>)>>,
}

impl Hello {
    fn good() -> Self {
        Hello {
            version: 0x0303,
            random: [0x5a; 32],
            session_id: vec![0x77; 32],
            suite: 0xc02b,
            compression: 0,
            exts: Some(vec![(23, vec![]), (0xff01, vec![0]), (11, vec![1, 0])]),
        }
    }

    fn with_ext(mut self, ty: u16, data: &[u8]) -> Self {
        self.exts
            .get_or_insert_with(Vec::new)
            .push((ty, data.to_vec()));
        self
    }

    fn without_ext(mut self, ty: u16) -> Self {
        self.exts.as_mut().unwrap().retain(|(t, _)| *t != ty);
        self
    }

    fn encode(&self) -> Vec<u8> {
        let mut body = self.version.to_be_bytes().to_vec();
        body.extend_from_slice(&self.random);
        body.push(self.session_id.len() as u8);
        body.extend_from_slice(&self.session_id);
        body.extend_from_slice(&self.suite.to_be_bytes());
        body.push(self.compression);
        if let Some(exts) = &self.exts {
            let mut block = Vec::new();
            for (ty, data) in exts {
                block.extend_from_slice(&ty.to_be_bytes());
                block.extend_from_slice(&(data.len() as u16).to_be_bytes());
                block.extend_from_slice(data);
            }
            body.extend_from_slice(&(block.len() as u16).to_be_bytes());
            body.extend_from_slice(&block);
        }
        let mut message = vec![2];
        message.extend_from_slice(&(body.len() as u32).to_be_bytes()[1..]);
        message.extend_from_slice(&body);
        message
    }
}

fn result(hello: &Hello) -> Result<(), Error> {
    read(&hello.encode(), &offer()).map(|_| ())
}

#[test]
fn a_good_server_hello_settles_the_suite_and_extensions() {
    let hello = Hello::good()
        .with_ext(16, &[0, 3, 2, b'h', b'2'])
        .with_ext(28, &[0x40, 0x01])
        .with_ext(0, &[]);
    let message = hello.encode();
    let sh = read(&message, &offer()).unwrap();
    assert_eq!(sh.suite, CipherSuite::EcdheEcdsaAes128GcmSha256);
    assert_eq!(sh.random, &[0x5a; 32]);
    assert_eq!(sh.alpn, Some(&b"h2"[..]));
    assert_eq!(sh.record_size_limit, Some(0x4001));
    // without renegotiation_info and ec_point_formats, and with no session id
    let mut bare = Hello::good().without_ext(0xff01).without_ext(11);
    bare.session_id.clear();
    assert_eq!(result(&bare), Ok(()));
}

#[test]
fn the_downgrade_sentinels_come_before_the_version() {
    for (version, last) in [(0x0303, 1), (0x0303, 0), (0x0302, 0), (0x0302, 1)] {
        let mut hello = Hello::good();
        hello.version = version;
        hello.random[24..31].copy_from_slice(b"DOWNGRD");
        hello.random[31] = last;
        assert_eq!(result(&hello), Err(Error::Downgrade), "{version:#x} {last}");
    }
    let mut hello = Hello::good();
    hello.version = 0x0302;
    assert_eq!(result(&hello), Err(Error::ProtocolVersion));
}

#[test]
fn session_ids_suites_and_compression_are_checked() {
    let mut hello = Hello::good();
    hello.session_id = SESSION_ID.to_vec();
    assert_eq!(result(&hello), Err(Error::IllegalParameter));
    let mut hello = Hello::good();
    hello.session_id = vec![1; 33];
    assert_eq!(result(&hello), Err(Error::DecodeError));
    for suite in [0xc02f, 0x1301, 0xc013] {
        let mut hello = Hello::good();
        hello.suite = suite;
        assert_eq!(result(&hello), Err(Error::IllegalParameter), "{suite:#x}");
    }
    let mut hello = Hello::good();
    hello.compression = 1;
    assert_eq!(result(&hello), Err(Error::IllegalParameter));
}

#[test]
fn extended_master_secret_is_required() {
    assert_eq!(
        result(&Hello::good().without_ext(23)),
        Err(Error::ExtendedMasterSecretRequired)
    );
    let mut none = Hello::good();
    none.exts = None;
    assert_eq!(result(&none), Err(Error::ExtendedMasterSecretRequired));
    let bad = Hello::good().without_ext(23).with_ext(23, &[0]);
    assert_eq!(result(&bad), Err(Error::DecodeError));
}

#[test]
fn renegotiation_info_must_be_empty() {
    for data in [&[][..], &[1, 0], &[0, 0], &[1]] {
        let hello = Hello::good().without_ext(0xff01).with_ext(0xff01, data);
        assert_eq!(result(&hello), Err(Error::BadRenegotiationInfo), "{data:?}");
    }
}

#[test]
fn each_extension_is_checked() {
    let cases: [(u16, &[u8], Error); 13] = [
        (11, &[0], Error::DecodeError),
        (11, &[1, 1], Error::IllegalParameter),
        (0, &[0], Error::DecodeError),
        (16, &[0, 3, 2, b'h', b'3'], Error::IllegalParameter),
        (
            16,
            &[0, 6, 2, b'h', b'2', 2, b'h', b'2'],
            Error::IllegalParameter,
        ),
        (16, &[0, 3, 2, b'h'], Error::DecodeError),
        (28, &[0, 63], Error::IllegalParameter),
        (28, &[0, 64, 0], Error::DecodeError),
        (51, &[], Error::IllegalParameter),
        (13, &[], Error::IllegalParameter),
        (43, &[3, 3], Error::IllegalParameter),
        (35, &[], Error::UnsupportedExtension),
        (5, &[], Error::UnsupportedExtension),
    ];
    for (ty, data, error) in cases {
        let hello = Hello::good().without_ext(ty).with_ext(ty, data);
        assert_eq!(result(&hello), Err(error), "{ty} {data:?}");
    }
    let twice = Hello::good().with_ext(23, &[]);
    assert_eq!(result(&twice), Err(Error::IllegalParameter));
}

#[test]
fn answers_to_extensions_never_sent_are_refused() {
    let quiet = Offer12 {
        suites: SUITES,
        alpn: &[],
        sent_server_name: false,
        session_id: &[],
    };
    let alpn = Hello::good().with_ext(16, &[0, 3, 2, b'h', b'2']).encode();
    assert_eq!(read(&alpn, &quiet).err(), Some(Error::UnsupportedExtension));
    let name = Hello::good().with_ext(0, &[]).encode();
    assert_eq!(read(&name, &quiet).err(), Some(Error::UnsupportedExtension));
}
