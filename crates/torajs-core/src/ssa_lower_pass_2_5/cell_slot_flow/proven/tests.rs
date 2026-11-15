//! A decode out of `any` behind a split call's class tag test.

use super::super::tests::{any, module, open};
use super::{HDR_WORD_MASK, HDR_WORD_OFF};
use crate::ssa::{
    BinOp, ClassLayoutMeta, FieldMetaSpec, Function, IPred, InstKind, Module, Operand, StructId,
    Terminator, Type,
};

/// Class rows 1 `{a, b}` and 2 `{x, y}` over the test module's
/// layouts 0 `{a}`, 1 `{a, b}`, 2 `{x, y}`.
fn rows(m: &mut Module) {
    for fields in [["a", "b"], ["x", "y"]] {
        m.class_layouts.push(ClassLayoutMeta {
            class_name: "C".into(),
            shown: None,
            child_offsets: Vec::new(),
            field_metadata: (fields.iter().enumerate())
                .map(|(i, n)| FieldMetaSpec {
                    name: (*n).into(),
                    offset: 24 + 8 * i as u32,
                    type_tag: 1,
                })
                .collect(),
            is_named: true,
            is_generic: false,
            methods: Vec::new(),
        });
    }
}

/// Where the decode sits against the class tag test.
#[derive(Clone, Copy, Debug)]
enum At {
    /// The block the test enters when it holds, its one predecessor.
    Guarded,
    /// The block the test leaves for when it fails.
    Unguarded,
    /// A block both arms of the test reach.
    Join,
    /// The entry block, which the test branches back to when it
    /// holds.
    Entry,
}

/// An `any` decoded as a cell of layout `sid` behind the split's
/// class tag test for `tags`, placed as `at` says.
fn split(m: &mut Module, tags: &[u32], sid: u32, at: At) {
    let mut f = Function::new("f", Type::Void);
    let entry = f.add_block();
    let (next, wide) = (f.add_block(), f.add_block());
    let av = any(&mut f, entry);
    let bits = Operand::Value(f.append_inst(entry, InstKind::PtrToInt(av), Type::I64, None));
    let test = match at {
        At::Entry => next,
        _ => entry,
    };
    let p = f.append_inst(test, InstKind::IntToPtr(bits), Type::Ptr, None);
    let load = InstKind::Load(Type::I64, Operand::Value(p), HDR_WORD_OFF);
    let word = Operand::Value(f.append_inst(test, load, Type::I64, None));
    let and = InstKind::BinOp(BinOp::And, word, Operand::ConstI64(HDR_WORD_MASK));
    let masked = Operand::Value(f.append_inst(test, and, Type::I64, None));
    let mut hit = None;
    for &t in tags {
        let want = Operand::ConstI64((i64::from(t) << 32) | torajs_abi::Tag::Obj as i64);
        let eq = f.append_inst(
            test,
            InstKind::ICmp(IPred::Eq, masked, want),
            Type::Bool,
            None,
        );
        hit = Some(match hit {
            None => eq,
            Some(h) => {
                let or = InstKind::BinOp(BinOp::Or, Operand::Value(h), Operand::Value(eq));
                f.append_inst(test, or, Type::Bool, None)
            }
        });
    }
    let (then_blk, else_blk, decode) = match at {
        At::Guarded | At::Join => (next, wide, next),
        At::Unguarded => (wide, next, next),
        At::Entry => (entry, wide, entry),
    };
    let cond = Operand::Value(hit.expect("a tag"));
    let branch = Terminator::CondBr {
        cond,
        then_blk,
        else_blk,
    };
    f.set_term(test, branch);
    let cell = Type::Obj(StructId(sid));
    f.append_inst(decode, InstKind::IntToPtr(bits), cell, None);
    match at {
        At::Entry => f.set_term(entry, Terminator::Br(next)),
        _ => f.set_term(next, Terminator::Ret(None)),
    }
    match at {
        At::Join => f.set_term(wide, Terminator::Br(next)),
        _ => f.set_term(wide, Terminator::Ret(None)),
    }
    m.funcs.push(f);
}

#[test]
fn a_decode_behind_a_class_tag_test_of_extending_rows_keeps_the_slot_closed() {
    for sid in [0, 1] {
        let mut m = module();
        rows(&mut m);
        split(&mut m, &[1], sid, At::Guarded);
        assert!(!open(&m)[sid as usize], "sid {sid}");
    }
}

#[test]
fn a_foreign_row_or_an_unguarded_block_opens_the_slot() {
    let cases = [
        (&[2][..], At::Guarded),
        (&[1, 2][..], At::Guarded),
        (&[1][..], At::Unguarded),
        (&[1][..], At::Join),
        (&[1][..], At::Entry),
    ];
    for (tags, at) in cases {
        let mut m = module();
        rows(&mut m);
        split(&mut m, tags, 0, at);
        assert!(open(&m)[0], "tags {tags:?}, at {at:?}");
    }
}
