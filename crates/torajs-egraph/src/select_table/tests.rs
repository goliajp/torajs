use super::*;
use torajs_core::ssa::{Block, BlockId, Terminator, ValueInfo};

/// `f(%0) = ` the chain over `(key, value)` from the innermost test
/// out, defaulting to `default`; the root select is returned.
fn chain_fn(tests: &[(i64, i64)], default: i64) -> Function {
    let mut values = vec![ValueInfo {
        ty: Type::I64,
        name: None,
    }];
    let mut insts = Vec::new();
    let mut prev = Operand::ConstI64(default);
    for &(k, v) in tests {
        let c = ValueId(values.len() as u32);
        values.push(ValueInfo {
            ty: Type::Bool,
            name: None,
        });
        let s = ValueId(values.len() as u32);
        values.push(ValueInfo {
            ty: Type::I64,
            name: None,
        });
        insts.push(Inst {
            result: Some(c),
            kind: InstKind::ICmp(IPred::Eq, Operand::Value(ValueId(0)), Operand::ConstI64(k)),
            origin: None,
        });
        insts.push(Inst {
            result: Some(s),
            kind: InstKind::Select(Type::I64, Operand::Value(c), Operand::ConstI64(v), prev),
            origin: None,
        });
        prev = Operand::Value(s);
    }
    Function {
        name: "f".into(),
        params: vec![],
        ret: Type::I64,
        values,
        blocks: vec![Block {
            id: BlockId(0),
            insts,
            term: Terminator::Ret(Some(prev)),
        }],
        current_origin: None,
        throw_ledger: None,
        local: false,
        origin: Default::default(),
    }
}

/// Evaluate the single-block function at `x` (the ops this pass emits
/// and the chain it reads).
fn eval(func: &Function, x: i64) -> i64 {
    let mut env: HashMap<ValueId, i64> = HashMap::default();
    env.insert(ValueId(0), x);
    let read = |env: &HashMap<ValueId, i64>, o: &Operand| match o {
        Operand::ConstI64(c) => *c,
        Operand::Value(v) => env[v],
        _ => unreachable!(),
    };
    for inst in &func.blocks[0].insts {
        let r = match &inst.kind {
            InstKind::ICmp(p, a, b) => {
                let (a, b) = (read(&env, a), read(&env, b));
                let t = match p {
                    IPred::Eq => a == b,
                    IPred::Ult => (a as u64) < (b as u64),
                    _ => unreachable!(),
                };
                t as i64
            }
            InstKind::Select(_, c, t, e) => {
                if read(&env, c) != 0 {
                    read(&env, t)
                } else {
                    read(&env, e)
                }
            }
            InstKind::BinOp(op, a, b) => {
                let (a, b) = (read(&env, a), read(&env, b));
                match op {
                    BinOp::Sub => a.wrapping_sub(b),
                    BinOp::Add => a.wrapping_add(b),
                    BinOp::Shl => a.wrapping_shl(b as u32),
                    BinOp::LShr => ((a as u64).wrapping_shr(b as u32)) as i64,
                    BinOp::And => a & b,
                    _ => unreachable!(),
                }
            }
            _ => unreachable!(),
        };
        env.insert(inst.result.unwrap(), r);
    }
    match &func.blocks[0].term {
        Terminator::Ret(Some(o)) => read(&env, o),
        _ => unreachable!(),
    }
}

fn run(func: &Function) -> (Function, SelectTableStats) {
    let mut module = Module {
        funcs: vec![func.clone()],
        ..Default::default()
    };
    let stats = form_select_tables(&mut module);
    (module.funcs.pop().unwrap(), stats)
}

fn agrees(tests: &[(i64, i64)], default: i64, probes: &[i64]) -> SelectTableStats {
    let before = chain_fn(tests, default);
    let (after, stats) = run(&before);
    for &x in probes {
        assert_eq!(eval(&before, x), eval(&after, x), "x = {x}");
    }
    stats
}

const PROBES: [i64; 12] = [i64::MIN, -1, 0, 39, 40, 41, 42, 43, 44, 45, 46, i64::MAX];

#[test]
fn the_punctuator_chain_becomes_one_table() {
    let stats = agrees(&[(40, 5), (42, 4), (45, 3), (43, 2)], 6, &PROBES);
    assert_eq!(stats.tables, 1);
    assert_eq!(stats.selects, 4);
}

#[test]
fn the_outer_test_of_a_repeated_key_wins() {
    let stats = agrees(&[(40, 5), (42, 4), (40, 9), (43, 2)], 6, &PROBES);
    assert_eq!(stats.tables, 1);
}

#[test]
fn negative_values_and_keys_ride_the_bias() {
    let probes = [-9, -8, -7, -6, -5, -4, -3, 0, 7];
    let stats = agrees(&[(-8, -100), (-6, 50), (-5, 7), (-3, 0)], -1, &probes);
    assert_eq!(stats.tables, 1);
}

#[test]
fn three_tests_stay_compares() {
    let stats = agrees(&[(40, 5), (42, 4), (45, 3)], 6, &PROBES);
    assert_eq!(stats.tables, 0);
}

#[test]
fn keys_too_far_apart_stay_compares() {
    let stats = agrees(
        &[(0, 1), (10, 2), (100, 3), (1000, 4)],
        0,
        &[0, 10, 100, 1000, 5],
    );
    assert_eq!(stats.tables, 0);
}

#[test]
fn values_too_wide_for_the_span_stay_compares() {
    // 9 keys of 8-bit values do not fit 64 bits
    let tests: Vec<(i64, i64)> = (0..9).map(|k| (k, 25 * k)).collect();
    let stats = agrees(&tests, 0, &[0, 4, 8, 9]);
    assert_eq!(stats.tables, 0);
}

#[test]
fn a_chain_value_read_elsewhere_stays() {
    let mut f = chain_fn(&[(40, 5), (42, 4), (45, 3), (43, 2)], 6);
    // the innermost select's result is also returned through a store-
    // free second reader
    let inner = f.blocks[0].insts[1].result.unwrap();
    let r = ValueId(f.values.len() as u32);
    f.values.push(ValueInfo {
        ty: Type::I64,
        name: None,
    });
    f.blocks[0].insts.push(Inst {
        result: Some(r),
        kind: InstKind::BinOp(BinOp::Add, Operand::Value(inner), Operand::ConstI64(0)),
        origin: None,
    });
    let (_, stats) = run(&f);
    assert_eq!(stats.tables, 0);
}
