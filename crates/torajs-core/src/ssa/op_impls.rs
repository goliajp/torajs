//! The operand and operator enums (`Operand` / `BinOp` / `IPred` /
//! `FPred`) with their stringify + helper methods, and the same
//! helpers on `Type` (`as_str`, `is_copy`, `is_refcounted`,
//! `is_pointer_shaped`, in `type_impls`) — all data-driven match arms
//! over the variant.

mod type_impls;

use super::ValueId;
use std::hash::{Hash, Hasher};

// PartialEq + Eq + Hash are implemented manually below so `ConstF64`
// can compare and hash by IEEE 754 bit pattern (NaN-stable; required
// by the egraph GVN map where two textually identical f64 constants
// must collapse even if one of them is NaN, matching Cranelift's
// `gvn_map.rs` treatment of the same edge case).
#[derive(Debug, Clone, Copy)]
pub enum Operand {
    Value(ValueId),
    ConstI64(i64),
    /// i32 constants only ever come up as `main`'s `ret 0` for now.
    ConstI32(i32),
    ConstF64(f64),
    ConstBool(bool),
    /// `null` literal value for a pointer-shaped slot (Str / Obj / Arr /
    /// Closure / FnSig). At codegen we emit `ptr_t.const_null()` —
    /// exactly the in-band 0 sentinel JS treats as nullish. Cheaper
    /// than ConstI64(0) since no inttoptr is needed.
    ConstPtrNull,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BinOp {
    // Integer
    Add,
    Sub,
    Mul,
    /// Signed quotient truncated toward zero, defined for every input
    /// on every target: `x / 0` is 0 and `i64::MIN / -1` wraps to
    /// `i64::MIN` (AArch64 `sdiv`; x86-64 checks the two divisors
    /// `idiv` traps on).
    SDiv,
    /// The remainder of [`BinOp::SDiv`], `x - (x / y) * y`, with the
    /// dividend's sign: `x % 0` is `x` and `i64::MIN % -1` is 0.
    SRem,
    And,
    Or,
    Xor,
    Shl,
    AShr, // arithmetic (signed) shift right
    LShr, // logical shift right
    // Floating point, IEEE 754 binary64. A NaN result's bits are the
    // target's. Where `TargetFacts::fp_default_nan` (AArch64 with
    // FPCR.DN) every NaN result is the default NaN 0x7FF8_0000_0000_0000.
    // Elsewhere (x86-64 SSE) a NaN operand propagates quieted: a
    // signaling NaN comes out with its quiet bit set, the rest of its
    // payload kept; with two NaN operands only the emitted instruction's
    // first source propagates; an invalid operation on non-NaNs gives
    // 0xFFF8_0000_0000_0000. So no target carries a signaling NaN
    // (the F64 `undefined` sentinel is one) through arithmetic unchanged
    FAdd,
    FSub,
    FMul,
    FDiv,
    /// Floating-point remainder — IEEE 754 fmod-shaped, used for JS
    /// Number `%` when either operand is f64 (V3-18 m1.h.41).
    FRem,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum IPred {
    Eq,
    Ne,
    Slt,
    Sgt,
    Sle,
    Sge,
    /// unsigned: one compare answers `0 <= x < n` for an `n >= 0`
    Ult,
    Uge,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FPred {
    Oeq,
    One,
    Olt,
    Ogt,
    Ole,
    Oge,
    /// Unordered-or-not-equal — true if either operand is NaN OR
    /// the values differ. Required for JS `!==` / `!=` on f64
    /// (NaN !== NaN must be true per spec §7.2.16).
    Une,
}

impl BinOp {
    pub fn as_str(self) -> &'static str {
        match self {
            BinOp::Add => "add",
            BinOp::Sub => "sub",
            BinOp::Mul => "mul",
            BinOp::SDiv => "sdiv",
            BinOp::SRem => "srem",
            BinOp::And => "and",
            BinOp::Or => "or",
            BinOp::Xor => "xor",
            BinOp::Shl => "shl",
            BinOp::AShr => "ashr",
            BinOp::LShr => "lshr",
            BinOp::FAdd => "fadd",
            BinOp::FSub => "fsub",
            BinOp::FMul => "fmul",
            BinOp::FDiv => "fdiv",
            BinOp::FRem => "frem",
        }
    }
}

impl IPred {
    pub fn as_str(self) -> &'static str {
        match self {
            IPred::Eq => "eq",
            IPred::Ne => "ne",
            IPred::Slt => "slt",
            IPred::Sgt => "sgt",
            IPred::Sle => "sle",
            IPred::Sge => "sge",
            IPred::Ult => "ult",
            IPred::Uge => "uge",
        }
    }
}

impl FPred {
    pub fn as_str(self) -> &'static str {
        match self {
            FPred::Oeq => "oeq",
            FPred::One => "one",
            FPred::Olt => "olt",
            FPred::Ogt => "ogt",
            FPred::Ole => "ole",
            FPred::Oge => "oge",
            FPred::Une => "une",
        }
    }
}

// `Operand` carries an `f64` constant variant; the auto-derived
// `PartialEq` / `Hash` would either reject f64 entirely (Eq) or
// produce hashes that don't agree with equality (since `NaN != NaN`
// in IEEE 754). The egraph GVN map needs both `Eq` and a stable
// `Hash` so duplicate-constant detection collapses two `ConstF64(x)`
// uses into one e-class entry even when `x.is_nan()`.
//
// Treatment is the standard SSA-optimizer approach (Cranelift's
// `cranelift/codegen/src/ir/immediates.rs` does the same): compare
// and hash the IEEE 754 bit pattern via `f64::to_bits()`. Two NaNs
// with identical bit patterns are equal; +0.0 and -0.0 have distinct
// bit patterns and so hash distinctly, matching the conservative
// behaviour GVN needs (sign of zero is observable in JS via `1/x`).
impl PartialEq for Operand {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Operand::Value(a), Operand::Value(b)) => a == b,
            (Operand::ConstI64(a), Operand::ConstI64(b)) => a == b,
            (Operand::ConstI32(a), Operand::ConstI32(b)) => a == b,
            (Operand::ConstF64(a), Operand::ConstF64(b)) => a.to_bits() == b.to_bits(),
            (Operand::ConstBool(a), Operand::ConstBool(b)) => a == b,
            (Operand::ConstPtrNull, Operand::ConstPtrNull) => true,
            _ => false,
        }
    }
}

impl Eq for Operand {}

impl Hash for Operand {
    fn hash<H: Hasher>(&self, state: &mut H) {
        // Mix the discriminant first so two different variants holding
        // the same bit pattern (e.g. ConstI64(0) and ConstPtrNull) hash
        // distinctly.
        std::mem::discriminant(self).hash(state);
        match self {
            Operand::Value(v) => v.hash(state),
            Operand::ConstI64(x) => x.hash(state),
            Operand::ConstI32(x) => x.hash(state),
            Operand::ConstF64(x) => x.to_bits().hash(state),
            Operand::ConstBool(b) => b.hash(state),
            Operand::ConstPtrNull => {}
        }
    }
}
