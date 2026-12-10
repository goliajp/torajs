use torajs_pe::{IMAGE_REL_AMD64_ADDR32NB, IMAGE_REL_AMD64_REL32, IMAGE_SCN_LNK_NRELOC_OVFL};
use torajs_rtimage::archive::ArMember;
use torajs_rtimage::member_name::MemberName;

use super::object::{Object, RDATA, Target};
use crate::coff::read::object::CoffMemberObj;

/// An object of one section holding `n` relocations, the `k`th at
/// `k` to row 0 (`r`) or, every third, to the undefined `far`, and a
/// second section with one relocation.
fn object(n: u32) -> Vec<u8> {
    let mut o = Object::default();
    let s = o.section(".rdata", RDATA, 4, vec![0; n as usize + 4]);
    o.define(
        crate::symbol::RowName::Ours(&crate::symbol::test_symbol("r")),
        s,
        0,
        false,
        false,
    );
    for k in 0..n {
        let to = if k % 3 == 2 {
            Target::named(crate::symbol::RowName::Ours(&crate::symbol::test_symbol(
                "far",
            )))
        } else {
            Target::Row(0)
        };
        o.reloc(s, k, IMAGE_REL_AMD64_ADDR32NB, to);
    }
    let t = o.section(".text", RDATA, 16, vec![0; 8]);
    o.reloc(
        t,
        4,
        IMAGE_REL_AMD64_REL32,
        Target::named(crate::symbol::RowName::Ours(&crate::symbol::test_symbol(
            "far",
        ))),
    );
    o.bytes()
}

fn parse(data: &[u8]) -> CoffMemberObj<'_> {
    CoffMemberObj::parse(ArMember {
        name: MemberName::new("o.obj"),
        data,
    })
    .unwrap()
}

#[test]
fn relocation_counts_past_16_bits_round_trip_through_the_overflow_record() {
    for n in [0xffff, 0x1_0000, 0x1_0005] {
        let bytes = object(n);
        let o = parse(&bytes);
        let h = o.sections()[0].header;
        let overflow = n > 0xffff;
        assert_eq!(
            h.characteristics & IMAGE_SCN_LNK_NRELOC_OVFL != 0,
            overflow,
            "{n:#x}"
        );
        assert_eq!(h.number_of_relocations, 0xffff);
        let relocs = o.relocs(1).unwrap();
        assert_eq!(relocs.len(), n as usize);
        for (k, r) in (0..).zip(&relocs) {
            assert_eq!(r.virtual_address, k);
            assert_eq!(r.symbol_table_index, if k % 3 == 2 { 1 } else { 0 });
            assert_eq!(r.kind, IMAGE_REL_AMD64_ADDR32NB);
        }
        // the next section's table starts past the first's, header
        // record included
        let next = o.sections()[1].header;
        assert_eq!(next.characteristics & IMAGE_SCN_LNK_NRELOC_OVFL, 0);
        let first_table = u64::from(h.pointer_to_relocations);
        let table_len = 10 * (u64::from(n) + u64::from(overflow));
        assert_eq!(u64::from(next.pointer_to_raw_data), first_table + table_len);
        let tail = o.relocs(2).unwrap();
        assert_eq!(tail.len(), 1);
        assert_eq!(
            (tail[0].virtual_address, tail[0].symbol_table_index),
            (4, 1)
        );
        let names: Vec<&[u8]> = o.symbols().unwrap().iter().map(|s| s.name).collect();
        assert_eq!(names, [b"r".as_slice(), b"far"]);
    }
}
