//! The records of RFC 8448 §3, opened and sealed byte for byte.

mod common;

use common::{hex, hex_array};
use torajs_crypto::cpu::CpuFeatures;
use torajs_tls::record::{ContentType, HEADER_LEN, RecordCipher, RecordHeader};
use torajs_tls::{Alert, AlertDescription, AlertLevel, MIN_BUFFER_LEN};

include!("data/rfc8448_s3.rs");

/// One direction under one traffic key: the records it carries, in order.
struct Direction {
    name: &'static str,
    key: &'static str,
    iv: &'static str,
    records: &'static [(ContentType, &'static str, &'static str)],
}

const DIRECTIONS: &[Direction] = &[
    Direction {
        name: "server handshake",
        key: SERVER_HS_KEY,
        iv: SERVER_HS_IV,
        records: &[(ContentType::Handshake, SERVER_HS_PAYLOAD, SERVER_HS_RECORD)],
    },
    Direction {
        name: "client handshake",
        key: CLIENT_HS_KEY,
        iv: CLIENT_HS_IV,
        records: &[(
            ContentType::Handshake,
            CLIENT_FINISHED_PAYLOAD,
            CLIENT_FINISHED_RECORD,
        )],
    },
    Direction {
        name: "server application",
        key: SERVER_AP_KEY,
        iv: SERVER_AP_IV,
        records: &[
            (
                ContentType::Handshake,
                SERVER_NST_PAYLOAD,
                SERVER_NST_RECORD,
            ),
            (
                ContentType::ApplicationData,
                SERVER_APPDATA_PAYLOAD,
                SERVER_APPDATA_RECORD,
            ),
            (
                ContentType::Alert,
                SERVER_ALERT_PAYLOAD,
                SERVER_ALERT_RECORD,
            ),
        ],
    },
    Direction {
        name: "client application",
        key: CLIENT_AP_KEY,
        iv: CLIENT_AP_IV,
        records: &[
            (
                ContentType::ApplicationData,
                CLIENT_APPDATA_PAYLOAD,
                CLIENT_APPDATA_RECORD,
            ),
            (
                ContentType::Alert,
                CLIENT_ALERT_PAYLOAD,
                CLIENT_ALERT_RECORD,
            ),
        ],
    },
];

const CPUS: [CpuFeatures; 2] = [CpuFeatures::portable(), CpuFeatures::compile_time()];

fn cipher(d: &Direction, cpu: CpuFeatures) -> RecordCipher {
    RecordCipher::aes_128_gcm(&hex_array(d.key), &hex_array(d.iv), cpu)
}

#[test]
fn opening_the_trace_records_gives_the_trace_payloads() {
    let mut count = 0;
    for cpu in CPUS {
        for d in DIRECTIONS {
            let mut c = cipher(d, cpu);
            for (seq, &(content_type, payload, record)) in d.records.iter().enumerate() {
                assert_eq!(c.sequence_number(), seq as u64);
                let mut buf = hex(record);
                let header = RecordHeader::parse(buf.first_chunk().unwrap()).unwrap();
                assert_eq!(header.record_len(), buf.len(), "{} #{seq}", d.name);
                let opened = c.open(&mut buf).unwrap();
                assert_eq!(opened.content_type(), content_type, "{} #{seq}", d.name);
                assert_eq!(buf[opened.range()], hex(payload), "{} #{seq}", d.name);
                count += 1;
            }
        }
    }
    assert_eq!(count, 2 * 7);
}

#[test]
fn sealing_the_trace_payloads_gives_the_trace_records() {
    let mut count = 0;
    for cpu in CPUS {
        for d in DIRECTIONS {
            let mut c = cipher(d, cpu);
            for (seq, &(content_type, payload, record)) in d.records.iter().enumerate() {
                let payload = hex(payload);
                let mut buf = vec![0xee; MIN_BUFFER_LEN];
                buf[HEADER_LEN..HEADER_LEN + payload.len()].copy_from_slice(&payload);
                let len = c.seal(content_type, &mut buf, payload.len(), 0).unwrap();
                assert_eq!(buf[..len], hex(record), "{} #{seq}", d.name);
                assert!(
                    buf[len..].iter().all(|&b| b == 0xee),
                    "wrote past the record"
                );
                count += 1;
            }
            assert_eq!(c.sequence_number(), d.records.len() as u64);
        }
    }
    assert_eq!(count, 2 * 7);
}

#[test]
fn the_trace_alerts_are_close_notify() {
    for payload in [CLIENT_ALERT_PAYLOAD, SERVER_ALERT_PAYLOAD] {
        let alert = Alert::parse(&hex(payload)).unwrap();
        assert_eq!(alert.level(), AlertLevel::Warning);
        assert_eq!(alert.description(), AlertDescription::CloseNotify);
        assert_eq!(alert.encode().as_slice(), hex(payload));
    }
}

#[test]
fn the_trace_hello_records_frame_as_plaintext() {
    let hellos = [
        (CLIENT_HELLO_PAYLOAD, CLIENT_HELLO_RECORD, 0x0301),
        (SERVER_HELLO_PAYLOAD, SERVER_HELLO_RECORD, 0x0303),
    ];
    for (payload, record, version) in hellos {
        let (payload, record) = (hex(payload), hex(record));
        let header = RecordHeader::parse(record.first_chunk().unwrap()).unwrap();
        header.check_plaintext().unwrap();
        assert_eq!(header.content_type(), ContentType::Handshake);
        assert_eq!(header.legacy_version(), version);
        assert_eq!(header.record_len(), record.len());
        assert_eq!(record[HEADER_LEN..], payload);

        let built = RecordHeader::new(ContentType::Handshake, payload.len())
            .unwrap()
            .with_legacy_version(version);
        assert_eq!(built, header);
        assert_eq!(built.encode(), record[..HEADER_LEN]);
    }
}
