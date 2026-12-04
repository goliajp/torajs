//! What the judgments a program's link makes from the program's SSA
//! read off a unit's functions, which reach the link as machine code:
//! each call (callee and the arguments a judgment can pin), each
//! constant header store and each string literal spelled. A program
//! that links the unit adds them to its own; with them a judgment
//! answers as it does for the program compiled whole, or keeps more
//! where it would have followed a value the facts do not carry.
//!
//! Carried as the unit's scan fact [`FACT`]: per function with any,
//! `func n_calls { name body n_args { kind [i64 | bytes] }* }*
//! n_stores { i32 }* n_strings { bytes }*`, little-endian, `bytes` a
//! `u32` length and the bytes, `body` one byte, 1 when the callee has
//! a body in the unit, `kind` 1 for a constant `i64` argument, 2 for a
//! Latin-1 string literal or its any box, 0 for any other.

use std::collections::HashMap;

use torajs_core::ssa::{FuncId, Function, InstKind, Module, Operand, ValueId};

/// The scan fact's name.
pub const FACT: &str = "link_judgments";

/// The box a literal key takes into the any world (`super.m`).
pub const BOX_STR: &str = "__torajs_anyv_box_str_slot";

/// An argument of a call, as far as the facts pin it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Arg {
    /// A value the facts do not follow.
    Other,
    /// A constant `i64`.
    Int(i64),
    /// A Latin-1 string literal, or the any box of one: its bytes.
    Lit(Vec<u8>),
}

impl Arg {
    /// The constant, for an [`Arg::Int`].
    pub fn int(&self) -> Option<i64> {
        match self {
            Arg::Int(v) => Some(*v),
            _ => None,
        }
    }
}

/// A call a function makes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Call {
    /// The callee's name in the unit's SSA.
    pub callee: String,
    /// Whether the callee has a body in the unit: its own facts are
    /// read, as a judgment reads a program's function with a body.
    pub has_body: bool,
    pub args: Vec<Arg>,
}

/// One function's calls, header stores and spelled literals.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FnFacts {
    pub calls: Vec<Call>,
    /// Each 4-byte store of a constant `i32` (a cell header's tag and
    /// flags).
    pub header_stores: Vec<i32>,
    /// The bytes of each Latin-1 string literal the function spells,
    /// once each, whatever it does with it.
    pub strings: Vec<Vec<u8>>,
}

/// The facts of the functions `funcs` (by unit index, their `FuncId`s
/// in `module`); `Err` for one whose SSA a judgment reads otherwise.
pub fn encode(module: &Module, funcs: &[FuncId]) -> Result<Vec<u8>, String> {
    let mut out = Vec::new();
    for (k, id) in funcs.iter().enumerate() {
        let f = &module.funcs[id.0 as usize];
        if f.name.starts_with(torajs_core::ssa::TAIL_COPY_PREFIX) {
            return Err(format!("`{}`: a tail copy's method sites", f.name));
        }
        let facts = of(module, f);
        if facts != FnFacts::default() {
            write(&mut out, k as u32, &facts);
        }
    }
    Ok(out)
}

fn of(module: &Module, f: &Function) -> FnFacts {
    let insts = || f.blocks.iter().flat_map(|b| &b.insts);
    let mut facts = FnFacts::default();
    let mut lits: HashMap<ValueId, &[u8]> = HashMap::new();
    for i in insts() {
        if let (InstKind::StaticStrRef(s) | InstKind::StringRef(s), Some(r)) = (&i.kind, i.result) {
            let lit = &module.strings[s.0 as usize];
            if lit.is_latin1 {
                lits.insert(r, &lit.bytes);
                if !facts.strings.contains(&lit.bytes) {
                    facts.strings.push(lit.bytes.clone());
                }
            }
        }
    }
    for i in insts() {
        if let (InstKind::Call(callee, args), Some(r)) = (&i.kind, i.result)
            && module.func_name(callee.fid()) == BOX_STR
            && let [Operand::Value(v)] = args.as_slice()
            && let Some(&bytes) = lits.get(v)
        {
            lits.insert(r, bytes);
        }
    }
    for i in insts() {
        match &i.kind {
            InstKind::Call(callee, args) => {
                let args = (args.iter())
                    .map(|a| match a {
                        Operand::ConstI64(v) => Arg::Int(*v),
                        Operand::Value(v) => {
                            lits.get(v).map_or(Arg::Other, |b| Arg::Lit(b.to_vec()))
                        }
                        _ => Arg::Other,
                    })
                    .collect();
                facts.calls.push(Call {
                    callee: module.func_name(callee.fid()).to_string(),
                    has_body: !module.funcs[callee.0 as usize].is_declaration(),
                    args,
                });
            }
            InstKind::Store(Operand::ConstI32(v), _, 4) => facts.header_stores.push(*v),
            _ => {}
        }
    }
    facts
}

/// The facts [`encode`] wrote, by unit function index; `Err` when the
/// bytes do not read as them.
pub fn decode(mut data: &[u8]) -> Result<Vec<(u32, FnFacts)>, String> {
    let mut out = Vec::new();
    while !data.is_empty() {
        let func = word(&mut data)?;
        let mut facts = FnFacts::default();
        for _ in 0..word(&mut data)? {
            let callee = bytes(&mut data)?;
            let callee = String::from_utf8(callee).map_err(|e| e.to_string())?;
            let has_body = take::<1>(&mut data)?[0] != 0;
            let mut args = Vec::new();
            for _ in 0..word(&mut data)? {
                args.push(match take::<1>(&mut data)?[0] {
                    0 => Arg::Other,
                    1 => Arg::Int(take::<8>(&mut data).map(i64::from_le_bytes)?),
                    2 => Arg::Lit(bytes(&mut data)?),
                    k => return Err(format!("argument kind {k}")),
                });
            }
            facts.calls.push(Call {
                callee,
                has_body,
                args,
            });
        }
        for _ in 0..word(&mut data)? {
            facts
                .header_stores
                .push(take::<4>(&mut data).map(i32::from_le_bytes)?);
        }
        for _ in 0..word(&mut data)? {
            facts.strings.push(bytes(&mut data)?);
        }
        out.push((func, facts));
    }
    Ok(out)
}

fn write(out: &mut Vec<u8>, func: u32, facts: &FnFacts) {
    put(out, func);
    put(out, facts.calls.len() as u32);
    for c in &facts.calls {
        put_bytes(out, c.callee.as_bytes());
        out.push(u8::from(c.has_body));
        put(out, c.args.len() as u32);
        for a in &c.args {
            match a {
                Arg::Other => out.push(0),
                Arg::Int(v) => {
                    out.push(1);
                    out.extend_from_slice(&v.to_le_bytes());
                }
                Arg::Lit(b) => {
                    out.push(2);
                    put_bytes(out, b);
                }
            }
        }
    }
    put(out, facts.header_stores.len() as u32);
    for v in &facts.header_stores {
        out.extend_from_slice(&v.to_le_bytes());
    }
    put(out, facts.strings.len() as u32);
    for s in &facts.strings {
        put_bytes(out, s);
    }
}

fn put(out: &mut Vec<u8>, v: u32) {
    out.extend_from_slice(&v.to_le_bytes());
}

fn put_bytes(out: &mut Vec<u8>, b: &[u8]) {
    put(out, b.len() as u32);
    out.extend_from_slice(b);
}

fn word(data: &mut &[u8]) -> Result<u32, String> {
    take::<4>(data).map(u32::from_le_bytes)
}

fn bytes(data: &mut &[u8]) -> Result<Vec<u8>, String> {
    let len = word(data)? as usize;
    let b = data.get(..len).ok_or("truncated")?.to_vec();
    *data = &data[len..];
    Ok(b)
}

fn take<const N: usize>(data: &mut &[u8]) -> Result<[u8; N], String> {
    let (head, rest) = data.split_first_chunk::<N>().ok_or("truncated")?;
    *data = rest;
    Ok(*head)
}

#[cfg(test)]
mod tests {
    use super::*;
    use torajs_core::ssa::{Function, StringLiteral, Type};

    #[test]
    fn facts_read_back() {
        let facts = FnFacts {
            calls: vec![
                Call {
                    callee: "__torajs_anyv_class_register".into(),
                    has_body: false,
                    args: vec![Arg::Int(-3), Arg::Other, Arg::Lit(b"cause".to_vec())],
                },
                Call {
                    callee: "__new_Error".into(),
                    has_body: true,
                    args: Vec::new(),
                },
            ],
            header_stores: vec![0x0001_0009],
            strings: vec![b"cause".to_vec()],
        };
        let mut bytes = Vec::new();
        write(&mut bytes, 7, &facts);
        write(&mut bytes, 9, &FnFacts::default());
        assert_eq!(
            decode(&bytes),
            Ok(vec![(7, facts), (9, FnFacts::default())])
        );
        assert!(decode(&bytes[..bytes.len() - 1]).is_err());
    }

    /// A literal key and its box read as the literal; a parameter does not.
    #[test]
    fn a_literal_argument_and_its_box_are_pinned() {
        let mut m = Module::default();
        m.strings.push(StringLiteral::encode_from_str("cause"));
        m.funcs
            .push(Function::new("__torajs_any_member_get_tag", Type::I64));
        m.funcs.push(Function::new(BOX_STR, Type::Any));
        let mut f = Function::new("f", Type::Void);
        let p = f.add_param(Type::Any, "o");
        let b = f.add_block();
        let s = torajs_core::ssa::StringId(0);
        let lit = f.append_inst(b, InstKind::StaticStrRef(s), Type::Str, None);
        let boxed = InstKind::Call(
            torajs_core::ssa::CallTarget::post_settle(FuncId(1)),
            vec![Operand::Value(lit)],
        );
        let boxed = f.append_inst(b, boxed, Type::Any, None);
        for key in [
            Operand::Value(lit),
            Operand::Value(boxed),
            Operand::Value(p),
        ] {
            let call = InstKind::Call(
                torajs_core::ssa::CallTarget::post_settle(FuncId(0)),
                vec![Operand::Value(p), key],
            );
            f.append_inst(b, call, Type::I64, None);
        }
        let facts = of(&m, &f);
        let keys: Vec<&Arg> = (facts.calls.iter())
            .filter(|c| c.callee == "__torajs_any_member_get_tag")
            .map(|c| &c.args[1])
            .collect();
        let cause = Arg::Lit(b"cause".to_vec());
        assert_eq!(keys, [&cause, &cause, &Arg::Other]);
        assert_eq!(facts.strings, [b"cause".to_vec()]);
    }
}
