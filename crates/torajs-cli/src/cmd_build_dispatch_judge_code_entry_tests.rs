//! The run-time source entry reading over hand-built functions, one
//! road shape each, and over the fixtures written to reach it.

use std::collections::BTreeSet;

use torajs_codegen::isa::{Arm64, Isa};
use torajs_core::ssa::{
    BlockId, CallTarget, FuncId, Function, InstKind, Module, Operand, Terminator, Type,
};
use torajs_core::{check, lexer, parser, ssa_lower};

use crate::cmd_build_dispatch_judge::MID_CARRIERS;
use crate::cmd_build_dispatch_judge_code_entry::{
    ATTR_DEFINE, BULK_DEFINE, Class, DESC_DEFINES, FP_SOURCES, HANDOUTS, INDEX_CALL, NAMED_CALLS,
    READS, REFLECT_NS, SYMBOL_WALKS, TAGGED_HANDOUTS, Verdict, WELL_KNOWN,
};
use crate::cmd_build_dispatch_judge_code_roads::collect;

struct Prog {
    m: Module,
    f: Function,
    b: BlockId,
}

impl Prog {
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

    fn lit(&mut self, s: &str) -> Operand {
        let id = self.m.intern_string(s.as_bytes().to_vec());
        let v = (self.f).append_inst(self.b, InstKind::StaticStrRef(id), Type::Str, None);
        Operand::Value(v)
    }

    fn param(&mut self) -> Operand {
        Operand::Value(self.f.add_param(Type::Any, "p"))
    }

    fn call(&mut self, name: &str, args: Vec<Operand>) -> Operand {
        let fid = self.ext(name);
        let v = (self.f).append_inst(
            self.b,
            InstKind::Call(CallTarget::post_settle(fid), args),
            Type::Any,
            None,
        );
        Operand::Value(v)
    }

    /// `o[key]` through the tag and value reads, boxed.
    fn read(&mut self, o: Operand, key: Operand) -> Operand {
        let args = vec![o, key];
        let tag = self.call("__torajs_any_member_get_tag", args.clone());
        let val = self.call("__torajs_any_member_get_value", args);
        self.call("__torajs_anyv_box_from_pair", vec![tag, val])
    }

    /// Hand `v` to a call the walk does not know.
    fn leak(&mut self, v: Operand) {
        self.call("__torajs_any_call", vec![v]);
    }

    /// Close the current function and open the next.
    fn next_fn(&mut self) {
        let mut f = Function::new("user2", Type::Any);
        self.b = f.add_block();
        let done = std::mem::replace(&mut self.f, f);
        let mut done = done;
        done.set_term(BlockId(0), Terminator::Ret(None));
        self.m.add_function(done);
    }

    fn judge(mut self) -> Verdict {
        self.next_fn();
        let live = vec![true; self.m.funcs.len()];
        collect(&self.m, &live, &Default::default()).verdict()
    }
}

fn class_of(build: impl FnOnce(&mut Prog)) -> Class {
    let mut p = Prog::new();
    build(&mut p);
    p.judge().class
}

fn ns_static_id(ns: &str, name: &str) -> i64 {
    (0..)
        .find(|&i| torajs_rc::ns_static_meta(i).is_some_and(|r| r.ns == ns && r.name == name))
        .expect("the static is in the table")
}

#[test]
fn each_fallback_trigger_class_is_judged_without_the_fallback_flag() {
    use Class::{No, RuntimeKey, Unknown, Yes};
    let index_call = |key: fn(&mut Prog) -> Operand, want| {
        let got = class_of(|p| {
            let (r, k) = (p.param(), key(p));
            p.call(INDEX_CALL.0, vec![r, k]);
        });
        assert_eq!(got, want);
    };
    // F1
    index_call(|p| p.lit("constructor"), Yes);
    index_call(|p| p.lit("toString"), No);
    index_call(Prog::param, RuntimeKey);
    // F2, F5
    for name in ["__torajs_proxy_new", "__torajs_anyv_construct"] {
        assert_eq!(
            class_of(|p| {
                p.call(name, vec![]);
            }),
            No,
            "{name}"
        );
    }
    // F3, and F4 without anything that could read the constructor
    for (name, want) in [
        ("__torajs_builtin_ctor_value", Yes),
        ("__torajs_builtin_proto_method_value", No),
    ] {
        assert_eq!(
            class_of(|p| {
                p.call(name, vec![Operand::ConstI64(13)]);
            }),
            want
        );
        assert_eq!(
            class_of(|p| {
                p.call(name, vec![Operand::ConstI64(14)]);
            }),
            No
        );
    }
    // F6, F7
    let method = |mid: i64, name: fn(&mut Prog) -> Operand| {
        class_of(|p| {
            let (r, n) = (p.param(), name(p));
            p.call(
                "__torajs_any_method_call",
                vec![r, Operand::ConstI64(mid), n],
            );
        })
    };
    assert_eq!(method(torajs_rc::ANY_METHOD_CALL, |p| p.lit("call")), No);
    assert_eq!(method(0, |p| p.lit("constructor")), Yes);
    assert_eq!(method(0, |p| p.lit("frobnicate")), No);
    assert_eq!(method(0, Prog::param), RuntimeKey);
    // F8
    let got = class_of(|p| {
        let (r, mid) = (p.param(), p.param());
        p.call("__torajs_any_method_call", vec![r, mid]);
    });
    assert_eq!(got, Unknown);
    // F9
    let id = ns_static_id("Reflect", "get");
    let cell = |p: &mut Prog| {
        p.call("__torajs_ns_static_cell", vec![Operand::ConstI64(id)]);
    };
    assert_eq!(class_of(cell), RuntimeKey);
}

#[test]
fn a_later_spelled_escape_is_seen_past_an_earlier_heir_or_runtime_key() {
    let mut p = Prog::new();
    // a class extending Array (tag 1), then a run-time keyed read whose
    // answer leaves the function
    let mut args = vec![Operand::ConstI64(1); 4];
    args.push(Operand::ConstI64(1));
    p.call("__torajs_anyv_class_register", args);
    let (o, k) = (p.param(), p.param());
    let a = p.read(o, k);
    p.leak(a);
    p.next_fn();
    let c = p.lit("constructor");
    p.leak(c);
    let v = p.judge();
    assert_eq!(v.class, Class::Yes);
    assert!(v.via.starts_with("spelled:user2"), "{v:?}");
    assert!(v.roads.iter().any(|r| r.starts_with("key:user:")), "{v:?}");
}

#[test]
fn a_fixed_key_read_off_the_answer_other_than_name_or_length_escapes() {
    let off_ctor = |key: &'static str| {
        class_of(|p| {
            let (o, c) = (p.param(), p.lit("constructor"));
            let ctor = p.read(o, c);
            let k = p.lit(key);
            p.read(ctor, k);
        })
    };
    assert_eq!(off_ctor("name"), Class::No);
    assert_eq!(off_ctor("length"), Class::No);
    assert_eq!(off_ctor("foo"), Class::Yes);
    assert_eq!(off_ctor("prototype"), Class::Yes);
}

#[test]
fn a_function_prototype_is_no_only_without_any_constructor_or_runtime_key_read() {
    let with_fp = |more: fn(&mut Prog)| {
        let mut p = Prog::new();
        p.call(FP_SOURCES[0].0, vec![Operand::ConstI64(13)]);
        more(&mut p);
        let v = p.judge();
        (v.class, v.fp)
    };
    assert_eq!(with_fp(|_| {}), (Class::No, false));
    // g1: even a benign `x.constructor.name`
    let g1 = with_fp(|p| {
        let (o, c) = (p.param(), p.lit("constructor"));
        let ctor = p.read(o, c);
        let n = p.lit("name");
        p.read(ctor, n);
    });
    assert_eq!(g1, (Class::Yes, true));
    // g2: a run-time keyed read whose answer is dropped
    let g2 = with_fp(|p| {
        let (o, k) = (p.param(), p.param());
        p.read(o, k);
    });
    assert_eq!(g2, (Class::Yes, true));
    // g3: a descriptor bag is a road of its own
    let g3 = with_fp(|p| {
        p.call(HANDOUTS[6], vec![]);
    });
    assert_eq!(g3, (Class::Yes, false));
    // g3: a run-time keyed define
    let g3 = with_fp(|p| {
        let (o, k) = (p.param(), p.param());
        p.call(DESC_DEFINES[0].0, vec![o, k]);
    });
    assert_eq!(g3, (Class::Yes, true));
    // g4
    let g4 = with_fp(|p| {
        p.call(SYMBOL_WALKS[0], vec![]);
    });
    assert_eq!(g4, (Class::Yes, false));
}

#[test]
fn a_runtime_keyed_descriptor_define_is_a_runtime_key_road() {
    let define = |key: fn(&mut Prog) -> Operand| {
        class_of(|p| {
            let (o, k) = (p.param(), key(p));
            p.call(DESC_DEFINES[0].0, vec![o, k]);
        })
    };
    assert_eq!(define(Prog::param), Class::RuntimeKey);
    assert_eq!(define(|p| p.lit("enumerable")), Class::No);
    assert_eq!(define(|p| p.lit("constructor")), Class::Yes);
    assert_eq!(
        class_of(|p| {
            p.call(BULK_DEFINE, vec![]);
        }),
        Class::RuntimeKey
    );
    // a literal descriptor's define: it may change only the attributes
    let attrs = |key: fn(&mut Prog) -> Operand| {
        class_of(|p| {
            let (o, k) = (p.param(), key(p));
            let mut args = vec![o, k];
            args.extend([4, 0, 1 << 4 | 1 << 1].map(Operand::ConstI64));
            p.call(ATTR_DEFINE.0, args);
        })
    };
    assert_eq!(attrs(Prog::param), Class::RuntimeKey);
    assert_eq!(attrs(|p| p.lit("enumerable")), Class::No);
    assert_eq!(attrs(|p| p.lit("constructor")), Class::Yes);
    // the single descriptor read, and Reflect held as a value
    let gopd = |key: fn(&mut Prog) -> Operand| {
        class_of(|p| {
            let (o, k) = (p.param(), key(p));
            p.call("__torajs_anyv_get_property_descriptor", vec![o, k]);
        })
    };
    assert_eq!(gopd(Prog::param), Class::RuntimeKey);
    assert_eq!(gopd(|p| p.lit("constructor")), Class::Yes);
    let reflect = class_of(|p| {
        p.call(REFLECT_NS, vec![]);
    });
    assert_eq!(reflect, Class::RuntimeKey);
}

#[test]
fn a_species_symbol_used_outside_a_class_body_reaches_the_entry() {
    let species = |idx: i64, class_body: bool| {
        class_of(|p| {
            let s = p.call(WELL_KNOWN, vec![Operand::ConstI64(idx)]);
            if class_body {
                let t = Operand::ConstI64(300);
                p.call("__torajs_class_static_accessor_define", vec![t, s]);
            } else {
                p.leak(s);
            }
        })
    };
    assert_eq!(species(10, false), Class::Yes);
    assert_eq!(species(10, true), Class::No);
    assert_eq!(species(5, false), Class::No);
}

fn lower(src: &str) -> Module {
    let tokens = lexer::tokenize(src).expect("fixture lexes");
    let mut ast = parser::parse(src, &tokens).expect("fixture parses");
    ast.source = src.to_string();
    ast.warm_newline_cache();
    torajs_unit_build::run_ast_prelude(&mut ast).expect("prelude");
    torajs_unit_build::run_ast_desugar_pipeline(&mut ast).expect("desugar");
    let artifacts = check::check_with_arity(&ast).expect("fixture checks");
    ssa_lower::lower_with_arity(&ast, &artifacts, Arm64::FACTS)
}

/// The entries confirmed to be no road.
const AUDITED: &str = include_str!("cmd_build_dispatch_judge_code_entry_audited.txt");

fn is_road(name: &str) -> bool {
    HANDOUTS.contains(&name)
        || TAGGED_HANDOUTS.iter().any(|(n, _)| *n == name)
        || FP_SOURCES.iter().any(|(n, _)| *n == name)
        || READS.iter().any(|(n, _)| *n == name)
        || NAMED_CALLS.iter().any(|(n, ..)| *n == name)
        || MID_CARRIERS.iter().any(|(n, _)| *n == name)
        || DESC_DEFINES.iter().any(|(n, _)| *n == name)
        || SYMBOL_WALKS.contains(&name)
        || [
            ATTR_DEFINE.0,
            INDEX_CALL.0,
            BULK_DEFINE,
            REFLECT_NS,
            WELL_KNOWN,
            "__torajs_ns_static_cell",
        ]
        .contains(&name)
}

#[test]
fn every_declared_entry_is_a_road_or_audited() {
    let audited: Vec<&str> = AUDITED.lines().collect();
    assert!(audited.is_sorted(), "keep the audited list sorted");
    let both: Vec<&&str> = audited.iter().filter(|n| is_road(n)).collect();
    assert!(both.is_empty(), "audited but a road: {both:?}");
    let src = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/src/cmd_build_dispatch_judge_coerce_roles_tests.rs"
    ))
    .expect("the roles test source");
    let program = src
        .split("const PROGRAM: &str = r#\"")
        .nth(1)
        .and_then(|s| s.split("\"#;").next())
        .expect("the roles test program");
    let m = lower(program);
    let declared: BTreeSet<&str> = (m.funcs.iter())
        .filter(|f| f.blocks.is_empty() && f.name.starts_with("__torajs_"))
        .map(|f| f.name.as_str())
        .collect();
    assert!(
        declared.len() > 900,
        "only {} entries declared",
        declared.len()
    );
    let unfiled: Vec<&&str> = (declared.iter())
        .filter(|n| !is_road(n) && audited.binary_search(n).is_err())
        .collect();
    assert!(
        unfiled.is_empty(),
        "classify each entry as a road or audit it:\n{}",
        unfiled
            .iter()
            .map(|n| n.to_string())
            .collect::<Vec<_>>()
            .join("\n")
    );
}

#[test]
fn fixtures_that_reach_the_entry_are_not_judged_no() {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../conformance/cases");
    let names = (10..=16).map(|n| format!("0{n}"));
    for n in names.chain(["species-001".to_string()]) {
        let path = format!("{dir}/dynamic-code-host-{n}.ts");
        let src = std::fs::read_to_string(&path).expect("the fixture");
        let m = lower(&src);
        let live = vec![true; m.funcs.len()];
        let v = collect(&m, &live, &Default::default()).verdict();
        assert_ne!(v.class, Class::No, "{path}: {v:?}");
    }
}
