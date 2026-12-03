//! How tightly each expression binds, and the parentheses that follow
//! from it. An operand is written in parentheses exactly when its own
//! level is below the least its position accepts, so the output parses
//! back to the tree it was printed from.

use crate::ast::type_ann::marker;
use crate::ast::{BinOp, Expr, ExprId};

use super::Formatter;

pub(super) const SEQ: u8 = 1;
pub(super) const ASSIGN: u8 = 2;
pub(super) const COND: u8 = 3;
pub(super) const LOR: u8 = 4;
const LAND: u8 = 5;
const BOR: u8 = 6;
const BXOR: u8 = 7;
const BAND: u8 = 8;
const EQ: u8 = 9;
pub(super) const REL: u8 = 10;
const SHIFT: u8 = 11;
const ADD: u8 = 12;
const MUL: u8 = 13;
const EXP: u8 = 14;
pub(super) const UNARY: u8 = 15;
pub(super) const POSTFIX: u8 = 16;
/// member access, calls and `new` with arguments: a
/// LeftHandSideExpression
pub(super) const CALL: u8 = 17;
const PRIMARY: u8 = 18;

pub(super) fn binop_level(op: &BinOp) -> u8 {
    match op {
        BinOp::LOr => LOR,
        BinOp::LAnd => LAND,
        BinOp::BitOr => BOR,
        BinOp::BitXor => BXOR,
        BinOp::BitAnd => BAND,
        BinOp::Eq | BinOp::Neq | BinOp::LooseEq | BinOp::LooseNeq => EQ,
        BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge => REL,
        BinOp::Shl | BinOp::Shr | BinOp::UShr => SHIFT,
        BinOp::Add | BinOp::Sub => ADD,
        BinOp::Mul | BinOp::Div | BinOp::Mod => MUL,
        BinOp::Pow => EXP,
    }
}

fn level(e: &Expr) -> u8 {
    match e {
        Expr::Sequence { .. } => SEQ,
        Expr::Assign { .. } | Expr::ArrowFn { .. } => ASSIGN,
        Expr::Ternary { .. } => COND,
        Expr::Nullish { .. } => LOR,
        Expr::BinOp { op, .. } => binop_level(op),
        Expr::As { ty_ann, .. } if marker::is_nonnull(ty_ann) => CALL,
        Expr::As { .. } | Expr::InstanceOf { .. } => REL,
        Expr::Unary { .. } | Expr::TypeOf { .. } | Expr::Delete { .. } => UNARY,
        Expr::PostIncr { is_prefix, .. } => {
            if *is_prefix {
                UNARY
            } else {
                POSTFIX
            }
        }
        Expr::Member { .. }
        | Expr::OptChain { .. }
        | Expr::OptIndex { .. }
        | Expr::OptCall { .. }
        | Expr::Index { .. }
        | Expr::Call { .. }
        | Expr::New { .. }
        | Expr::NewDynamic { .. }
        | Expr::Super { .. } => CALL,
        _ => PRIMARY,
    }
}

/// `??` does not mix with `&&` or `||` without parentheses (§13.13).
fn mixes_with_nullish(e: &Expr) -> bool {
    matches!(
        e,
        Expr::BinOp {
            op: BinOp::LAnd | BinOp::LOr,
            ..
        }
    )
}

impl Formatter<'_> {
    /// Write `eid` where the least level accepted is `min`.
    pub(super) fn fmt_prec(&mut self, eid: ExprId, min: u8) {
        let paren = level(self.ast.get_expr(eid)) < min || self.ast.optchain.paren.contains(&eid);
        self.fmt_paren_if(eid, paren);
    }

    pub(super) fn fmt_paren_if(&mut self, eid: ExprId, paren: bool) {
        if paren {
            self.write("(");
        }
        self.fmt_expr(eid);
        if paren {
            self.write(")");
        }
    }

    /// The operands of a binary operator at `lvl`; `nullish` for `??`
    /// and the two operators it does not mix with.
    pub(super) fn fmt_binary(&mut self, left: ExprId, op: &str, right: ExprId, lvl: u8) {
        let (lmin, rmin) = if lvl == EXP {
            (POSTFIX, EXP)
        } else {
            (lvl, lvl + 1)
        };
        let is_nullish = op == "??";
        let mixes = |f: &Self, e: ExprId| {
            let x = f.ast.get_expr(e);
            if is_nullish {
                mixes_with_nullish(x)
            } else if op == "&&" || op == "||" {
                matches!(x, Expr::Nullish { .. })
            } else {
                false
            }
        };
        let lp = level(self.ast.get_expr(left)) < lmin
            || mixes(self, left)
            || self.ast.optchain.paren.contains(&left);
        self.fmt_paren_if(left, lp);
        self.write(" ");
        self.write(op);
        self.write(" ");
        let rp = level(self.ast.get_expr(right)) < rmin
            || mixes(self, right)
            || self.ast.optchain.paren.contains(&right);
        self.fmt_paren_if(right, rp);
    }

    /// The callee of `new`: a MemberExpression, so a call anywhere on
    /// its object chain needs the parentheses.
    pub(super) fn fmt_new_callee(&mut self, eid: ExprId) {
        fn member_only(f: &Formatter<'_>, e: ExprId) -> bool {
            match f.ast.get_expr(e) {
                Expr::Member { obj, .. } | Expr::Index { obj, .. } => member_only(f, *obj),
                Expr::Ident(_) | Expr::UndefSlot(_) | Expr::This | Expr::NewTarget => true,
                _ => false,
            }
        }
        let bare = member_only(self, eid);
        self.fmt_paren_if(eid, !bare);
    }
}
