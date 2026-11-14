//! Whether the program's own code can lead to an ArrayBuffer, a typed
//! array or a DataView — the buffer world — by a road the link cannot
//! see past.
//!
//! Every buffer cell is minted by the one allocation entry
//! (`__torajs_arraybuffer_allocate`), and a view needs a buffer first,
//! so the link offers loud-reject stubs for the buffer kernels the
//! other runtime crates call by name
//! ([`crate::cmd_build_guarded_stubs::buffer_stubs`]), guarded on
//! that entry's text: a runtime road that mints a buffer (a text encoder, a digest)
//! keeps the entry live and every stub away. The road the guard cannot
//! judge is a call into a stubbed kernel that mints on the caller's
//! behalf, which the program's own code makes:
//!
//! - a call of a buffer entry (`new Uint8Array(n)`, a typed method, a
//!   subclass), [`names_buffer`], but for the three brand predicates,
//!   which mint nothing and stay unstubbed;
//! - a buffer constructor, prototype or method cell minted from a
//!   compile-time tag, when the tag is a buffer family's or not a
//!   constant ([`is_buffer_tag`]), and globalThis or the eval function
//!   as values, which hand out every global binding by a runtime key:
//!   constructing through such a cell enters the any lane's
//!   construct, which calls the stubbed create kernels;
//! - a reified `%TypedArray%.from` / `.of` ([`buffer_ns_static`]), which
//!   construct through their `this`.
//!
//! Any of them withholds the stubs. Everything else that reaches a
//! buffer constructor at run time (`v.constructor`, a prototype read)
//! reads it off a buffer the program already holds.

use torajs_core::ssa::Operand;

use crate::cmd_build_dispatch_judge_callee::CalleeFacts;

/// What the judgment scan saw of the buffer world: whether some call
/// of the program's own code is one of the roads above.
#[derive(Default)]
pub(crate) struct BufferWorld(bool);

impl BufferWorld {
    /// Observe a call, with `args`, to the callee `facts` describes.
    pub(crate) fn observe(&mut self, facts: &CalleeFacts, args: &[Operand]) {
        self.0 = self.0
            || facts.names_buffer
            || facts.ctor_handout.hands_out(args, is_buffer_tag)
            || (facts.ns_static_cell && buffer_ns_static(args));
    }

    /// Whether the link may be offered the buffer stubs.
    pub(crate) fn offered(&self) -> bool {
        !self.0
    }
}

/// The runtime entries of the buffer families.
const BUFFER_PREFIXES: [&str; 5] = [
    "__torajs_arraybuffer_",
    "__torajs_typedarray_",
    "__torajs_dataview_",
    "__torajs_uint8array_",
    "__torajs_view_extent",
];

/// The brand predicates: they answer no for any value outside the
/// world, and the link keeps them.
const PREDICATES: [&str; 3] = [
    "__torajs_arraybuffer_is_view",
    "__torajs_typedarray_is_kind",
    "__torajs_typedarray_is_uint8",
];

/// Whether a call to `name` can lead to a buffer-family cell.
pub(crate) fn names_buffer(name: &str) -> bool {
    BUFFER_PREFIXES.iter().any(|p| name.starts_with(p)) && !PREDICATES.contains(&name)
}

/// The builtin tags of the buffer families: ArrayBuffer's (the slot
/// right before the twelve typed-array kinds), the kinds', DataView's
/// (right after them) and the abstract %TypedArray%'s.
pub(crate) fn is_buffer_tag(tag: i64) -> bool {
    use torajs_rc::builtin_proto as bp;
    let arraybuffer = *bp::TYPEDARRAY_KIND_PROTO_TAGS.start() - 1;
    (arraybuffer..=bp::DATAVIEW_PROTO_TAG as i64).contains(&tag)
        || tag == bp::TYPEDARRAY_PROTO_TAG as i64
}

/// Whether the namespace-static mint with `args` reifies
/// `%TypedArray%.from` or `.of`; an id that is not a constant may be
/// one.
pub(crate) fn buffer_ns_static(args: &[Operand]) -> bool {
    match args.first() {
        Some(Operand::ConstI64(id)) => {
            torajs_rc::ns_static::ns_static_meta(*id).is_some_and(|r| r.ns == "TypedArray")
        }
        _ => true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use torajs_core::ssa::Module;
    use torajs_core::{check, lexer, parser, ssa_lower};

    fn lower(src: &str) -> Module {
        let tokens = lexer::tokenize(src).expect("fixture lexes");
        let mut ast = parser::parse(src, &tokens).expect("fixture parses");
        ast.source = src.to_string();
        ast.warm_newline_cache();
        torajs_unit_build::run_ast_prelude(&mut ast).expect("prelude");
        torajs_unit_build::run_ast_desugar_pipeline(&mut ast).expect("desugar");
        let artifacts = check::check_with_arity(&ast).expect("fixture checks");
        ssa_lower::lower_with_arity(
            &ast,
            &artifacts,
            <torajs_codegen::isa::Arm64 as torajs_codegen::isa::Isa>::FACTS,
        )
    }

    /// The judgment's verdict on `src`, every function live.
    fn offered(src: &str) -> bool {
        let m = lower(src);
        crate::cmd_build_dispatch_judge::judge(&m, &vec![true; m.funcs.len()], &[])
            .offer_buffer_stubs
    }

    #[test]
    fn a_program_without_buffers_is_offered_the_stubs() {
        assert!(offered(
            "const a: any = [1, 2]\nconsole.log(a[0], a.length)\n"
        ));
    }

    /// The text encoder mints through the allocation entry, which the
    /// link guard sees: the judgment leaves it to the link.
    #[test]
    fn a_text_encoder_is_left_to_the_link() {
        assert!(offered(
            "const u: any = new TextEncoder().encode(\"hi\")\nconsole.log(u.length)\n"
        ));
    }

    /// `ArrayBuffer.isView` asks a predicate the link never stubs.
    #[test]
    fn a_brand_test_keeps_them() {
        assert!(offered(
            "const o: any = { a: 1 }\nconsole.log(ArrayBuffer.isView(o))\n"
        ));
    }

    #[test]
    fn a_typed_buffer_call_withholds_them() {
        assert!(!offered("const u = new Uint8Array(2)\nconsole.log(u[0])\n"));
        assert!(!offered(
            "const b = new ArrayBuffer(8)\nconsole.log(b.byteLength)\n"
        ));
    }

    #[test]
    fn a_buffer_ctor_value_withholds_them() {
        assert!(!offered(
            "const C: any = Uint8Array\nconsole.log(new C(2).length)\n"
        ));
        assert!(!offered("const C: any = DataView\nconsole.log(typeof C)\n"));
    }

    #[test]
    fn globalthis_by_key_withholds_them() {
        assert!(!offered(
            "const C: any = (globalThis as any)[\"Uint8Array\"]\nconsole.log(typeof C)\n"
        ));
    }

    #[test]
    fn a_buffer_subclass_withholds_them() {
        assert!(!offered(
            "class B extends Uint8Array {}\nconsole.log(new B(2).length)\n"
        ));
    }

    /// The eval function hands out every global binding by a runtime
    /// key, as globalThis does.
    #[test]
    fn the_eval_value_withholds_them() {
        assert!(!offered("const e: any = eval\nconsole.log(typeof e)\n"));
    }

    /// `%TypedArray%.from` constructs through its `this`.
    #[test]
    fn a_reified_typed_array_static_withholds_them() {
        assert!(!offered(
            "const f: any = Int8Array.from\nconsole.log(typeof f)\n"
        ));
    }

    /// A tag operand that is not a constant may name a buffer family,
    /// and an ns-static id that is not one may be `%TypedArray%.from`.
    #[test]
    fn a_tag_that_is_not_a_constant_withholds_them() {
        use crate::cmd_build_dispatch_judge_regexp_world::CtorHandout;
        use torajs_core::ssa::ValueId;
        let unknown = [Operand::Value(ValueId(3))];
        assert!(CtorHandout::TagAt(0).hands_out(&unknown, is_buffer_tag));
        assert!(buffer_ns_static(&unknown));
        let map = [Operand::ConstI64(
            torajs_rc::builtin_proto::MAP_PROTO_TAG as i64,
        )];
        assert!(!CtorHandout::TagAt(0).hands_out(&map, is_buffer_tag));
        assert!(CtorHandout::TagAt(0).hands_out(&[Operand::ConstI64(20)], is_buffer_tag));
    }

    #[test]
    fn another_builtin_ctor_value_keeps_them() {
        assert!(offered("const C: any = Map\nconsole.log(new C().size)\n"));
    }

    #[test]
    fn the_buffer_tags_are_the_five_families() {
        assert!(is_buffer_tag(19) && is_buffer_tag(20) && is_buffer_tag(31));
        assert!(is_buffer_tag(32) && is_buffer_tag(39));
        assert!(!is_buffer_tag(18) && !is_buffer_tag(33) && !is_buffer_tag(40));
    }
}
