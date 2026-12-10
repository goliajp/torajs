use super::*;

#[test]
fn single_entry_with_one_method_layout_and_payload() {
    // 1 class, no child_offsets, no fields, 1 method "next" (adapter
    // fn id 7, no twin). Inner: name "next" (4B) + pad to 8 (4B) +
    // method_meta header (8B) + 1 MethodMeta (32B) = 48B. Outer:
    // 32B. Count: 4B.
    let class_layouts = [entry_with_methods(&[], vec![mmeta("next", 7)])];
    let layout = compute_user_class_layouts_layout(&class_layouts, 0x4000, 0x1_0000_4000, false);
    let e = &layout.entries[0];
    assert!(e.inner_vaddr.is_none());
    assert!(e.field_meta_array_vaddr.is_none());
    assert_eq!(e.methods.len(), 1);
    assert_eq!(e.methods[0].name_bytes, b"next");
    assert_eq!(e.methods[0].adapter_fn_id, Some(7));
    assert_eq!(e.method_meta_array_file_offset, 0x4008);
    assert_eq!(e.method_meta_array_vaddr, Some(0x1_0000_4008));
    assert_eq!(layout.total_size, 48 + 32 + 4);

    // Rebase order: method name_ptr, adapter_ptr (no twin target),
    // outer method_table_ptr.
    let fn_vaddrs = vec![0u64; 8];
    let mut fv = fn_vaddrs.clone();
    fv[7] = 0x1_0000_9000;
    let targets = compute_class_layouts_rebase_targets(&layout, &fv, 0x1_0000_0000, 0x1_0000_0000);
    assert_eq!(targets.len(), 3);
    let array = e.method_meta_array_vaddr.unwrap();
    // name_ptr slot @ array + 8 (header) + 0.
    assert_eq!(
        targets[0],
        (
            (array + 8) - 0x1_0000_0000,
            e.methods[0].name_vaddr - 0x1_0000_0000
        )
    );
    // adapter_ptr slot @ array + 8 + 16.
    assert_eq!(
        targets[1],
        (
            (array + 8 + 16) - 0x1_0000_0000,
            0x1_0000_9000 - 0x1_0000_0000
        )
    );
    // outer method_table_ptr @ entry + 24.
    assert_eq!(
        targets[2],
        ((e.entry_vaddr + 24) - 0x1_0000_0000, array - 0x1_0000_0000)
    );

    // Payload: 3 link values in the same order.
    let lvs = [0x1111u64, 0x2222u64, 0x3333u64];
    let payload = build_user_class_layouts_payload(&layout, &lvs);
    assert_eq!(payload.len() as u32, layout.total_size);
    // [0..4] name "next"; [4..8] pad.
    assert_eq!(&payload[0..4], b"next");
    // [8..12] header n_methods = 1.
    assert_eq!(u32::from_le_bytes(payload[8..12].try_into().unwrap()), 1);
    // [16..24] MethodMeta name_ptr = 0x1111.
    assert_eq!(
        u64::from_le_bytes(payload[16..24].try_into().unwrap()),
        0x1111
    );
    // [24..28] name_len = 4.
    assert_eq!(u32::from_le_bytes(payload[24..28].try_into().unwrap()), 4);
    // [32..40] adapter_ptr = 0x2222.
    assert_eq!(
        u64::from_le_bytes(payload[32..40].try_into().unwrap()),
        0x2222
    );
    // [40..48] twin_ptr — no twin, raw 0 (consumes no link value).
    assert_eq!(u64::from_le_bytes(payload[40..48].try_into().unwrap()), 0);
    // Outer entry starts at 48: method_table_ptr @ +24 = 0x3333.
    assert_eq!(
        u64::from_le_bytes(payload[72..80].try_into().unwrap()),
        0x3333
    );
    // Count @ 80.
    assert_eq!(u32::from_le_bytes(payload[80..84].try_into().unwrap()), 1);
}
