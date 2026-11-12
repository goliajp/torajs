use super::*;

#[test]
fn every_triple_is_spelled_once() {
    for (i, a) in TABLE.iter().enumerate() {
        for b in &TABLE[i + 1..] {
            assert_ne!(a.triple, b.triple);
        }
    }
}

#[test]
fn implemented_rows_round_trip_through_parse() {
    let mut n = 0;
    for t in implemented() {
        assert_eq!(Target::parse(t.triple()), Ok(t));
        n += 1;
    }
    assert_eq!(n, 5);
}

#[test]
fn darwin_arm64_is_mach_o() {
    let t = Target::parse("aarch64-apple-darwin").unwrap();
    assert_eq!(
        (t.isa(), t.os(), t.env(), t.format(), t.profile()),
        (
            Isa::Aarch64,
            Os::Darwin,
            Env::None,
            Format::MachO,
            Profile::Native
        )
    );
}

#[test]
fn linux_arm64_is_a_static_elf() {
    let t: Target = "aarch64-unknown-linux-musl".parse().unwrap();
    assert_eq!(
        (t.isa(), t.os(), t.env(), t.format()),
        (Isa::Aarch64, Os::Linux, Env::Musl, Format::Elf64)
    );
}

#[test]
fn linux_x86_64_is_a_static_elf() {
    let t: Target = "x86_64-unknown-linux-musl".parse().unwrap();
    assert_eq!(
        (t.isa(), t.os(), t.env(), t.format()),
        (Isa::X86_64, Os::Linux, Env::Musl, Format::Elf64)
    );
}

#[test]
fn planned_triples_are_not_yet_supported() {
    for s in TABLE.iter().filter(|s| s.status == Status::Planned) {
        assert_eq!(
            Target::parse(s.triple),
            Err(TargetError::NotYetSupported(s.triple))
        );
    }
}

#[test]
fn garbage_is_unknown() {
    assert_eq!(Target::parse("garbage"), Err(TargetError::Unknown));
    assert_eq!(Target::parse(""), Err(TargetError::Unknown));
}

#[test]
fn every_format_has_a_row_that_parses_or_is_planned() {
    for f in [
        Format::MachO,
        Format::Elf64,
        Format::Pe,
        Format::WasmComponent,
    ] {
        assert!(TABLE.iter().any(|s| s.format == f));
    }
}

#[test]
fn profiles_offer_nested_capability_sets() {
    let native = Profile::Native.available();
    let wasi = Profile::Wasi.available();
    let free = Profile::Freestanding.available();
    assert_eq!(native, CapabilitySet::all());
    assert!(!wasi.contains(Capability::Spawn));
    assert!(!wasi.contains(Capability::Ffi));
    assert_eq!(wasi - native, CapabilitySet::empty());
    assert!(free.is_empty());
}

#[test]
fn capability_names_round_trip() {
    for c in Capability::ALL {
        assert_eq!(Capability::from_name(c.name()), Some(c));
    }
    assert_eq!(Capability::from_name("net"), None);
}

#[test]
fn capability_set_algebra() {
    let a = CapabilitySet::of(Capability::FsRead).with(Capability::NetOut);
    let b = CapabilitySet::of(Capability::NetOut).with(Capability::Spawn);
    assert_eq!((a | b).len(), 3);
    assert_eq!(a & b, CapabilitySet::of(Capability::NetOut));
    assert_eq!(a - b, CapabilitySet::of(Capability::FsRead));
    let mut it = (a | b).iter();
    assert_eq!(it.next(), Some(Capability::FsRead));
    assert_eq!(it.next(), Some(Capability::NetOut));
    assert_eq!(it.next(), Some(Capability::Spawn));
    assert_eq!(it.next(), None);
    let collected: CapabilitySet = [Capability::Ffi, Capability::Env].into_iter().collect();
    assert_eq!(collected.len(), 2);
    assert_eq!(CapabilitySet::all().len(), Capability::ALL.len() as u32);
}

struct Buf {
    bytes: [u8; 256],
    len: usize,
}

impl fmt::Write for Buf {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        let end = self.len + s.len();
        self.bytes
            .get_mut(self.len..end)
            .ok_or(fmt::Error)?
            .copy_from_slice(s.as_bytes());
        self.len = end;
        Ok(())
    }
}

fn shown(v: &dyn fmt::Display) -> Buf {
    let mut b = Buf {
        bytes: [0; 256],
        len: 0,
    };
    fmt::write(&mut b, format_args!("{v}")).unwrap();
    b
}

fn text(b: &Buf) -> &str {
    core::str::from_utf8(&b.bytes[..b.len]).unwrap()
}

#[test]
fn display_forms() {
    let set = CapabilitySet::of(Capability::NetOut).with(Capability::FsRead);
    assert_eq!(text(&shown(&set)), "fs-read,net-out");
    assert_eq!(text(&shown(&CapabilitySet::empty())), "");
    let t = Target::parse("aarch64-apple-darwin").unwrap();
    assert_eq!(text(&shown(&t)), "aarch64-apple-darwin");
    assert_eq!(
        text(&shown(&Implemented)),
        "aarch64-apple-darwin, aarch64-unknown-linux-musl, x86_64-unknown-linux-musl, \
         x86_64-apple-darwin, x86_64-pc-windows-msvc"
    );
    assert_eq!(
        text(&shown(&TargetError::NotYetSupported("wasm32-wasip2"))),
        "target `wasm32-wasip2` is not yet supported \
         (supported: aarch64-apple-darwin, aarch64-unknown-linux-musl, \
         x86_64-unknown-linux-musl, x86_64-apple-darwin, x86_64-pc-windows-msvc)"
    );
}

#[cfg(all(target_arch = "aarch64", target_vendor = "apple"))]
#[test]
fn host_is_darwin_arm64() {
    assert_eq!(Target::host().unwrap().triple(), "aarch64-apple-darwin");
}

#[test]
fn default_profile_is_native() {
    assert_eq!(Profile::default(), Profile::Native);
    for t in implemented() {
        assert_eq!(t.profile(), Profile::default());
    }
}

#[test]
fn native_and_wasi_match_node() {
    for p in [Profile::Native, Profile::Wasi] {
        assert_eq!(p.conditions(), ["torajs", "node", "import", "module-sync"]);
    }
}

#[test]
fn freestanding_matches_neither_node_nor_browser() {
    let c = Profile::Freestanding.conditions();
    assert_eq!(c, ["torajs", "import", "module-sync"]);
    assert!(!c.contains(&"node") && !c.contains(&"browser"));
}

#[cfg(all(target_arch = "x86_64", target_os = "linux"))]
#[test]
fn x86_64_linux_host_is_static_musl() {
    assert_eq!(
        Target::host().unwrap().triple(),
        "x86_64-unknown-linux-musl"
    );
}

#[test]
fn lookup_finds_every_row_whatever_its_status() {
    for spec in TABLE {
        assert_eq!(TargetSpec::lookup(spec.triple), Some(spec));
    }
    assert_eq!(
        TargetSpec::lookup("wasm32-wasip2").map(|s| s.profile),
        Some(Profile::Wasi)
    );
    assert_eq!(TargetSpec::lookup("nope"), None);
}
