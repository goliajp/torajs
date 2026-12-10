//! The function-name, data-global and dispatch-table definitions a
//! module carries.

use crate::ssa::{FuncId, StringId, Type};

#[derive(Debug, Clone)]
pub struct FnNameEntry {
    /// Which fn this entry names. The link-time emitter resolves
    /// this to the fn's final vaddr through the standard symbol
    /// table + chain-fixup path.
    pub fn_id: FuncId,
    /// Surface name as the user wrote it. For top-level `function foo()`
    /// declarations this is `"foo"`; for `let f = () => {}` arrow
    /// expressions assigned to a single binding context, it's the
    /// binding name `"f"`; anonymous closures don't get an entry
    /// (runtime falls back to `[Function (anonymous)]`). A property
    /// key (a class method's row is named by its key, WTF-8).
    pub name: crate::ast::PropKey,
    /// String table id where the name's raw byte payload lives —
    /// `Module::strings[name_sid.0]`. The link layer turns this into
    /// the `__user_string_<sid>` alias for the rodata table's
    /// name_ptr chain-fixup target.
    pub name_sid: StringId,
    /// ES-spec `Function.length` — the count of leading params
    /// before the first default / rest param. Rides the
    /// rodata entry's former `_pad: u32` slot so the runtime
    /// `.length` read answers it without an ABI size change.
    pub arity: u32,
    /// String table id of the
    /// type-erased source text (`fn_source_erase::erase_types` over
    /// the recorded decl span), or `None` when the decl carries the
    /// (0,0) sentinel span (synthesized forwarders / bound wrappers).
    /// The link layer bakes it as the entry's `src_ptr` chain-fixup
    /// target; `None` emits a NULL src_ptr the runtime treats as
    /// "no source recorded".
    pub src_sid: Option<StringId>,
    /// ES `String.length` of the erased source (code units — same
    /// contract as the interned literal's `length`). 0 when
    /// `src_sid` is `None`.
    pub src_len: u32,
}

#[derive(Debug, Clone)]
pub struct DataGlobal {
    pub name: String,
    pub ty: Type,
    pub kind: DataGlobalKind,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DataGlobalKind {
    Binding,
    FnCell { of: String, naked: bool },
}

#[derive(Debug, Clone)]
pub struct VtableGlobal {
    /// Surface-level class name (`"Animal"`, `"Promise"`, etc.). The
    /// emitted symbol is `__vtable_<class_name>`.
    pub class_name: String,
    pub kind: TableKind,
    /// Slot[i] = the `__cm_<X>__<method[i]>` fn for whichever class
    /// X is the deepest ancestor of `class_name` (incl. itself) that
    /// has an own impl. None = no impl in MRO; the slot is null.
    /// Length matches `ast.method_index`'s entry count.
    pub fn_ids: Vec<Option<FuncId>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TableKind {
    Dispatch,
    ThenTwins,
}
