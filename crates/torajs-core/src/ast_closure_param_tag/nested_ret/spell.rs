//! The current annotation of every slot, read in one walk, and the
//! aligned spellings written back in another.

use std::collections::{HashMap, HashSet};

use super::super::push_child_stmts;
use super::{Delivery, Slot};
use crate::ast::Stmt;
use crate::ast_closure_param_tag_retag::push_child_stmts_mut;

/// One walk: the declared return of every function, and the current
/// spelling of every slot.
pub(super) fn spellings(
    stmts: &[Stmt],
    slots: &[Delivery],
) -> (HashMap<String, String>, HashMap<Slot, String>) {
    let wanted: HashSet<&Slot> = slots.iter().map(|d| &d.slot).collect();
    let mut rets = HashMap::new();
    let mut cur = HashMap::new();
    let mut stack: Vec<&Stmt> = stmts.iter().collect();
    while let Some(s) = stack.pop() {
        match s {
            Stmt::FnDecl {
                name,
                return_type,
                params,
                ..
            } => {
                if let Some(ann) = return_type {
                    rets.insert(name.clone(), ann.clone());
                    let slot = Slot::Ret(name.clone());
                    if wanted.contains(&slot) {
                        cur.insert(slot, ann.clone());
                    }
                }
                for (i, p) in params.iter().enumerate() {
                    let slot = Slot::Param(name.clone(), i);
                    if let Some(ann) = &p.type_ann
                        && wanted.contains(&slot)
                    {
                        cur.insert(slot, ann.clone());
                    }
                }
            }
            Stmt::LetDecl {
                type_ann: Some(ann),
                init,
                ..
            } if wanted.contains(&Slot::Let(*init)) => {
                cur.insert(Slot::Let(*init), ann.clone());
            }
            _ => {}
        }
        push_child_stmts(s, &mut stack);
    }
    (rets, cur)
}

pub(super) fn write_back(stmts: &mut [Stmt], want: &HashMap<Slot, String>) {
    let mut stack: Vec<&mut Stmt> = stmts.iter_mut().collect();
    while let Some(s) = stack.pop() {
        match s {
            Stmt::FnDecl {
                name,
                return_type,
                params,
                ..
            } => {
                if let Some(a) = want.get(&Slot::Ret(name.clone())) {
                    *return_type = Some(a.clone());
                }
                for (i, p) in params.iter_mut().enumerate() {
                    if let Some(a) = want.get(&Slot::Param(name.clone(), i)) {
                        p.type_ann = Some(a.clone());
                    }
                }
            }
            Stmt::LetDecl { type_ann, init, .. } => {
                if let Some(a) = want.get(&Slot::Let(*init)) {
                    *type_ann = Some(a.clone());
                }
            }
            _ => {}
        }
        push_child_stmts_mut(s, &mut stack);
    }
}
