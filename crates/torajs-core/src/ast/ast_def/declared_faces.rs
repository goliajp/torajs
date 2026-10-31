//! The types the declaration files of a program's JavaScript modules
//! give their exports, and where tsc reads a call at them.

use std::collections::HashMap;
use std::ops::Range;

use crate::ast::ExprId;

#[derive(Debug, Clone, Default)]
pub struct DeclaredFaces {
    /// The type a declaration file gives each exported top-level
    /// declaration of its module, by the name the declaration landed
    /// under, as the annotation spells it. It types nothing: the checker
    /// holds a call of one to the declared signature, as tsc does, and
    /// the lowering never reads it.
    pub fns: HashMap<String, String>,
    /// The arena ranges parsed from TypeScript source. tsc reads no
    /// JavaScript file it has a declaration file for, and checks no call
    /// in a JavaScript file, so only an expression in one of these is
    /// held to a declared signature.
    pub typescript: Vec<Range<u32>>,
}

impl DeclaredFaces {
    /// Record the arena range `exprs` as parsed from TypeScript source.
    pub fn typescript_source(&mut self, exprs: Range<usize>) {
        self.typescript.push(exprs.start as u32..exprs.end as u32);
    }

    /// Whether `eid` was parsed from TypeScript source.
    pub fn in_typescript(&self, eid: ExprId) -> bool {
        self.typescript.iter().any(|r| r.contains(&eid.0))
    }
}
