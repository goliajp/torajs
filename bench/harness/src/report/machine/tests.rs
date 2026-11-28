use std::collections::HashMap;

use super::*;

const IOREG: &str = r#"+-o Mac16,11  <class IOPlatformExpertDevice, id 0x100000215, registered, matched, active, busy 0 (162 ms), retain 39>
    {
      "IOPlatformUUIDHint" = "not-this-one"
      "IOPlatformSerialNumber" = "XXXXXXXXXX"
      "IOPlatformUUID" = "4F5D9C1B-2E3A-5B6C-8D7E-0A1B2C3D4E5F"
      "model" = <"Mac16,11">
    }
"#;

fn table(pairs: &[(&str, &str)]) -> impl Fn(&str) -> Option<String> {
    let m: HashMap<String, String> = pairs
        .iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect();
    move |k: &str| m.get(k).cloned()
}

fn m4_pro() -> Vec<(&'static str, &'static str)> {
    vec![
        ("hw.model", "Mac16,11"),
        ("machdep.cpu.brand_string", "Apple M4 Pro"),
        ("hw.memsize", "68719476736"),
        ("kern.osversion", "26C101"),
        (
            "kern.bootsessionuuid",
            "B1C2D3E4-0000-4000-8000-000000000001",
        ),
        ("hw.nperflevels", "2"),
        ("hw.perflevel0.name", "Performance"),
        ("hw.perflevel0.physicalcpu", "10"),
        ("hw.perflevel1.name", "Efficiency"),
        ("hw.perflevel1.physicalcpu", "4"),
    ]
}

#[test]
fn id_is_the_first_12_hex_of_the_uuid_digest() {
    let uuid = platform_uuid(IOREG).unwrap();
    assert_eq!(uuid, "4F5D9C1B-2E3A-5B6C-8D7E-0A1B2C3D4E5F");
    // printf %s <uuid> | shasum -a 256
    assert_eq!(id_of_uuid(&uuid), "7df5e72edc0b");
}

#[test]
fn a_listing_without_the_key_has_no_uuid() {
    assert_eq!(platform_uuid(""), None);
    assert_eq!(platform_uuid("\"IOPlatformUUIDHint\" = \"x\""), None);
    assert_eq!(platform_uuid("\"IOPlatformUUID\" = \"\""), None);
}

#[test]
fn cores_name_every_level_in_order() {
    assert_eq!(
        cores(&table(&m4_pro())).as_deref(),
        Some("Performance:10+Efficiency:4")
    );
    let m6 = table(&[
        ("hw.nperflevels", "3"),
        ("hw.perflevel0.name", "Super"),
        ("hw.perflevel0.physicalcpu", "2"),
        ("hw.perflevel1.name", "Performance"),
        ("hw.perflevel1.physicalcpu", "4"),
        ("hw.perflevel2.name", "Efficiency"),
        ("hw.perflevel2.physicalcpu", "6"),
    ]);
    assert_eq!(
        cores(&m6).as_deref(),
        Some("Super:2+Performance:4+Efficiency:6")
    );
}

#[test]
fn a_missing_level_leaves_cores_null() {
    let mut t = m4_pro();
    t.retain(|(k, _)| *k != "hw.perflevel1.physicalcpu");
    assert_eq!(cores(&table(&t)), None);
    assert_eq!(cores(&table(&[("hw.nperflevels", "0")])), None);
}

#[test]
fn every_value_is_null_where_the_system_gives_none() {
    let m = from_sources(None, &table(&[]), None);
    assert_eq!(m, Machine::default());
    let v = serde_json::to_value(&m).unwrap();
    for k in [
        "id",
        "model",
        "chip",
        "cores",
        "mem_bytes",
        "os_build",
        "name",
    ] {
        assert!(v[k].is_null(), "{k}");
    }
    assert!(v["boot"]["start"].is_null() && v["boot"]["end"].is_null());
}

#[test]
fn the_record_serialises_in_the_shape_readers_take() {
    let name = Some("bench.local".to_string());
    let m = from_sources(Some(IOREG), &table(&m4_pro()), name);
    let v = serde_json::to_value(&m).unwrap();
    assert_eq!(v["id"], "7df5e72edc0b");
    assert_eq!(v["model"], "Mac16,11");
    assert_eq!(v["chip"], "Apple M4 Pro");
    assert_eq!(v["cores"], "Performance:10+Efficiency:4");
    assert_eq!(v["mem_bytes"], 68_719_476_736u64);
    assert_eq!(v["os_build"], "26C101");
    assert_eq!(v["boot"]["start"], "B1C2D3E4-0000-4000-8000-000000000001");
    assert!(v["boot"]["end"].is_null());
    assert_eq!(v["name"], "bench.local");
    let back: Machine = serde_json::from_value(v).unwrap();
    assert_eq!(back, m);
}

#[test]
fn a_file_digest_matches_its_bytes() {
    let t = crate::testdir::TempDir::new("machine-sha");
    let p = t.0.join("tr");
    std::fs::write(&p, b"abc").unwrap();
    assert_eq!(
        file_sha256(&p).as_deref(),
        Some("ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad")
    );
    assert_eq!(file_sha256(&t.0.join("absent")), None);
}
