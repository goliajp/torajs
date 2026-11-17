//! A byte-memory interpreter for the fill-loop tests: the scalar
//! loop and its widened path run on the same arguments and leave
//! comparable memory.

use std::collections::BTreeMap;

use torajs_core::ssa::{
    BinOp, BlockId, FPred, Function, IPred, InstKind, Operand, Terminator, VecInst, VecOp,
};

#[derive(Clone, Copy, Debug)]
enum Val {
    I(i64),
    F(f64),
    V([u64; 2]),
}

impl Val {
    fn i(self) -> i64 {
        match self {
            Val::I(x) => x,
            other => panic!("not an i64: {other:?}"),
        }
    }

    fn f(self) -> f64 {
        match self {
            Val::F(x) => x,
            other => panic!("not an f64: {other:?}"),
        }
    }

    fn lanes(self) -> [u64; 2] {
        match self {
            Val::V(l) => l,
            other => panic!("not a vector: {other:?}"),
        }
    }

    fn bits(self) -> u64 {
        match self {
            Val::I(x) => x as u64,
            Val::F(x) => x.to_bits(),
            Val::V(_) => panic!("a vector has no scalar bits"),
        }
    }
}

/// What a run leaves: every byte written, the returned value's bits, and
/// how many vector stores ran.
#[derive(Debug, PartialEq)]
pub(super) struct Run {
    pub mem: BTreeMap<u64, u8>,
    pub ret: i64,
    pub vector_stores: usize,
}

fn write(mem: &mut BTreeMap<u64, u8>, addr: u64, bits: u64) {
    for (k, b) in bits.to_le_bytes().into_iter().enumerate() {
        mem.insert(addr.wrapping_add(k as u64), b);
    }
}

/// A small interpreter over the instructions the fill loop and its
/// widened path use, with a byte memory.
pub(super) fn run(f: &Function, args: [i64; 3]) -> Run {
    let mut env: Vec<Option<Val>> = vec![None; f.values.len()];
    for (p, a) in f.params.iter().zip(args) {
        env[p.0 as usize] = Some(Val::I(a));
    }
    let mut mem = BTreeMap::new();
    let mut vector_stores = 0;
    let mut cur = BlockId(0);
    for _ in 0..100_000 {
        let blk = &f.blocks[cur.0 as usize];
        for inst in &blk.insts {
            let get = |op: &Operand| match op {
                Operand::Value(x) => env[x.0 as usize].expect("read before def"),
                Operand::ConstI64(k) => Val::I(*k),
                Operand::ConstF64(x) => Val::F(*x),
                other => panic!("operand {other:?}"),
            };
            let out = match &inst.kind {
                InstKind::Copy(_, a) => get(a),
                InstKind::BinOp(op, a, b) => {
                    let (a, b) = (get(a).i(), get(b).i());
                    Val::I(match op {
                        BinOp::Add => a.wrapping_add(b),
                        BinOp::Sub => a.wrapping_sub(b),
                        BinOp::And => a & b,
                        BinOp::Or => a | b,
                        BinOp::Shl => a.wrapping_shl(b as u32),
                        other => panic!("binop {other:?}"),
                    })
                }
                InstKind::ICmp(p, a, b) => {
                    let (a, b) = (get(a).i(), get(b).i());
                    Val::I(i64::from(match p {
                        IPred::Slt => a < b,
                        IPred::Sle => a <= b,
                        IPred::Sgt => a > b,
                        IPred::Sge => a >= b,
                        IPred::Eq => a == b,
                        IPred::Ne => a != b,
                        IPred::Ult => (a as u64) < b as u64,
                        IPred::Uge => a as u64 >= b as u64,
                    }))
                }
                InstKind::FCmp(p, a, b) => {
                    let (a, b) = (get(a).f(), get(b).f());
                    Val::I(i64::from(match p {
                        FPred::Oeq => a == b,
                        FPred::One => a.partial_cmp(&b).is_some_and(|o| o.is_ne()),
                        FPred::Olt => a < b,
                        FPred::Ogt => a > b,
                        FPred::Ole => a <= b,
                        FPred::Oge => a >= b,
                        FPred::Une => a != b,
                    }))
                }
                InstKind::SiToFp(a) => Val::F(get(a).i() as f64),
                // the saturating conversion arm64's fcvtzs makes
                InstKind::FpToSi(a) => Val::I(get(a).f() as i64),
                InstKind::ZExtBoolToI64(a) => Val::I(get(a).i() & 1),
                InstKind::Select(_, c, a, b) => {
                    if get(c).i() != 0 {
                        get(a)
                    } else {
                        get(b)
                    }
                }
                InstKind::Vec(VecInst::Pair(_, a, b)) => Val::V([get(a).bits(), get(b).bits()]),
                InstKind::Vec(VecInst::Splat(_, a)) => Val::V([get(a).bits(); 2]),
                InstKind::Vec(VecInst::BinOp(VecOp::Add, a, b)) => {
                    let (a, b) = (get(a).lanes(), get(b).lanes());
                    Val::V([a[0].wrapping_add(b[0]), a[1].wrapping_add(b[1])])
                }
                InstKind::Vec(VecInst::SiToFp(a)) => {
                    Val::V(get(a).lanes().map(|l| (l as i64 as f64).to_bits()))
                }
                InstKind::StoreDynScaled8(x, base, idx) => {
                    let addr = get(base).i().wrapping_add(get(idx).i().wrapping_mul(8));
                    write(&mut mem, addr as u64, get(x).bits());
                    continue;
                }
                InstKind::StoreDyn(x, base, off) => {
                    let addr = get(base).i().wrapping_add(get(off).i());
                    write(&mut mem, addr as u64, get(x).bits());
                    continue;
                }
                InstKind::Store(x, ptr, off) => {
                    let addr = (get(ptr).i() as u64).wrapping_add(*off);
                    match get(x) {
                        Val::V([lo, hi]) => {
                            vector_stores += 1;
                            write(&mut mem, addr, lo);
                            write(&mut mem, addr.wrapping_add(8), hi);
                        }
                        s => write(&mut mem, addr, s.bits()),
                    }
                    continue;
                }
                other => panic!("interpreter has no {other:?}"),
            };
            env[inst.result.expect("a value").0 as usize] = Some(out);
        }
        cur = match &blk.term {
            Terminator::Br(b) => *b,
            Terminator::CondBr {
                cond,
                then_blk,
                else_blk,
            } => {
                let Operand::Value(x) = cond else { panic!() };
                if env[x.0 as usize].unwrap().i() != 0 {
                    *then_blk
                } else {
                    *else_blk
                }
            }
            Terminator::Ret(r) => {
                let ret = match r {
                    Some(Operand::Value(x)) => env[x.0 as usize].unwrap().bits() as i64,
                    _ => 0,
                };
                return Run {
                    mem,
                    ret,
                    vector_stores,
                };
            }
            Terminator::Unreachable => panic!("unreachable"),
        };
    }
    panic!("no exit in 100000 blocks");
}
