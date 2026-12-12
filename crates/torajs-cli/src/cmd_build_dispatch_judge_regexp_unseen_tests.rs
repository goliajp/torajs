//! `unseen_protocol_call` over hand-built functions: each makes one
//! keyed read or call, and the scan says whether a protocol method id
//! could hide behind it.

use torajs_core::ssa::{
    BlockId, CallTarget, FuncId, Function, InstKind, Module, Operand, SigId, Type, ValueId,
};

use crate::cmd_build_dispatch_judge_regexp_unseen::unseen_protocol_call;

struct Fixture {
    m: Module,
    f: Function,
    b: BlockId,
}

impl Fixture {
    fn new() -> Self {
        let mut f = Function::new("user", Type::Any);
        let b = f.add_block();
        Self {
            m: Module::default(),
            f,
            b,
        }
    }

    fn ext(&mut self, name: &str) -> FuncId {
        if let Some(i) = self.m.funcs.iter().position(|f| f.name == name) {
            return FuncId(i as u32);
        }
        self.m.add_function(Function::new(name, Type::Any))
    }

    fn lit(&mut self, s: &str) -> ValueId {
        let id = self.m.intern_string(s.as_bytes().to_vec());
        self.f
            .append_inst(self.b, InstKind::StaticStrRef(id), Type::Str, None)
    }

    fn call(&mut self, name: &str, args: Vec<Operand>, ty: Type) -> ValueId {
        let fid = self.ext(name);
        self.f.append_inst(
            self.b,
            InstKind::Call(CallTarget::post_settle(fid), args),
            ty,
            None,
        )
    }

    /// `recv[key]()` with no arguments.
    fn index_call(&mut self, recv: ValueId, key: ValueId) {
        let args = vec![
            Operand::Value(recv),
            Operand::Value(key),
            Operand::ConstPtrNull,
            Operand::ConstPtrNull,
            Operand::ConstI64(0),
        ];
        self.call("__torajs_any_index_method_call", args, Type::Any);
    }

    /// A well-known symbol by its `__torajs_symbol_well_known` index,
    /// boxed the way a key is.
    fn well_known_key(&mut self, idx: i64) -> ValueId {
        let sym = self.call(
            "__torajs_symbol_well_known",
            vec![Operand::ConstI64(idx)],
            Type::Symbol,
        );
        let pair = vec![Operand::ConstI64(4), Operand::Value(sym)];
        self.call("__torajs_anyv_box_from_pair", pair, Type::Any)
    }

    fn unseen(mut self) -> bool {
        self.m.add_function(self.f);
        unseen_protocol_call(&self.m, &vec![true; self.m.funcs.len()], false)
    }
}

#[test]
fn a_number_or_a_non_protocol_symbol_key_is_pinned() {
    let mut x = Fixture::new();
    let recv = x.f.add_param(Type::Any, "o");
    let zero = x.f.append_inst(
        x.b,
        InstKind::BoxAny(2, Operand::ConstI64(0)),
        Type::Any,
        None,
    );
    x.index_call(recv, zero);
    // Symbol.iterator
    let it = x.well_known_key(5);
    x.index_call(recv, it);
    assert!(!x.unseen());
}

#[test]
fn a_protocol_symbol_is_seen_wherever_it_is_read() {
    let mut x = Fixture::new();
    // Symbol.matchAll
    x.well_known_key(7);
    assert!(x.unseen());
}

#[test]
fn a_runtime_key_on_an_any_receiver_hides_the_id() {
    let mut x = Fixture::new();
    let recv = x.f.add_param(Type::Any, "o");
    let key = x.f.add_param(Type::Any, "k");
    x.index_call(recv, key);
    assert!(x.unseen());
}

#[test]
fn a_runtime_key_on_a_function_receiver_reads_no_protocol_method() {
    let mut x = Fixture::new();
    let fv = x.f.add_param(Type::Closure(SigId(0)), "f");
    let recv = x.f.append_inst(
        x.b,
        InstKind::BoxAny(4, Operand::Value(fv)),
        Type::Any,
        None,
    );
    let key = x.f.add_param(Type::Any, "k");
    x.call(
        "__torajs_any_index_get_keyed",
        vec![Operand::Value(recv), Operand::Value(key)],
        Type::Any,
    );
    assert!(!x.unseen());
}

#[test]
fn a_protocol_name_is_seen_unless_it_names_an_observed_call() {
    let mut x = Fixture::new();
    let recv = x.f.add_param(Type::Any, "s");
    let name = x.lit("split");
    let args = vec![
        Operand::Value(recv),
        Operand::ConstI64(torajs_rc::ANY_METHOD_SPLIT),
        Operand::Value(name),
    ];
    x.call("__torajs_any_method_call", args, Type::Any);
    assert!(!x.unseen());

    let mut x = Fixture::new();
    let recv = x.f.add_param(Type::Any, "s");
    let name = x.lit("split");
    x.call(
        "__torajs_any_member_get_value",
        vec![Operand::Value(recv), Operand::Value(name)],
        Type::I64,
    );
    assert!(x.unseen());
}

#[test]
fn a_proxy_walks_keys_of_its_own() {
    let mut x = Fixture::new();
    x.call("__torajs_proxy_new", Vec::new(), Type::Any);
    assert!(x.unseen());
}

#[test]
fn the_descriptor_bag_static_held_as_a_value_walks_keys() {
    let id = |name| torajs_rc::ns_static::ns_static_id("Object", name);
    let (bag, keys) = (id("getOwnPropertyDescriptors"), id("keys"));
    assert!(bag >= 0 && keys >= 0);
    let mut x = Fixture::new();
    x.call(
        "__torajs_ns_static_cell",
        vec![Operand::ConstI64(bag)],
        Type::Any,
    );
    assert!(x.unseen());
    let mut y = Fixture::new();
    y.call(
        "__torajs_ns_static_cell",
        vec![Operand::ConstI64(keys)],
        Type::Any,
    );
    assert!(!y.unseen());
}

#[test]
fn a_keyed_reader_static_held_as_a_value_hides_the_id() {
    use torajs_rc::ns_static::ns_static_id;
    let readers = [
        ns_static_id("Reflect", "get"),
        ns_static_id("Object", "getOwnPropertyDescriptor"),
        ns_static_id("Reflect", "getOwnPropertyDescriptor"),
    ];
    let own_keys = ns_static_id("Reflect", "ownKeys");
    assert!(readers.iter().all(|id| *id >= 0) && own_keys >= 0);
    let cell = |id| {
        let mut x = Fixture::new();
        x.call(
            "__torajs_ns_static_cell",
            vec![Operand::ConstI64(id)],
            Type::Any,
        );
        x.unseen()
    };
    for id in readers {
        assert!(cell(id));
    }
    assert!(!cell(own_keys));
    let mut x = Fixture::new();
    x.call("__torajs_ns_object_reflect", Vec::new(), Type::Any);
    assert!(x.unseen());
    let spelled = |s| {
        let mut x = Fixture::new();
        x.lit(s);
        x.unseen()
    };
    assert!(spelled("getOwnPropertyDescriptor"));
    assert!(spelled("getOwnPropertyDescriptors"));
    assert!(spelled("Reflect"));
    assert!(!spelled("keys"));
}
