//! Pass 0 `declare_intrinsic` group: fs module substrate (v0.3 #1).
//!
//! chunk 118 continuation of the Pass 0 multi-sub-sibling split
//! (chunks 110-117). 8 declarations covering sync read / write /
//! exists / append / unlink / mkdir / readdir / size.
//!
//! All take a path `Str`; write/append also take a body `Str`.
//! Return shapes:
//! - `read_file_sync(p) -> Str`
//! - `write_file_sync(p, body) -> Void`
//! - `exists_sync(p) -> Bool`
//! - `append_file_sync(p, body) -> Void`
//! - `unlink_sync(p) -> Void`
//! - `mkdir_sync(p) -> Void`
//! - `readdir_sync(p) -> Ptr` (T-18.b: Array<string>, ABI-typed as
//!   Ptr at the intrinsic boundary; call site re-types via Member-
//!   call dispatch knowing the static return type)
//! - `size_sync(p) -> I64` (T-18.c: size in bytes, -1 on stat
//!   failure or non-regular file; consumed by `Bun.file(p).size` +
//!   future `fs.statSync(p).size`)

use crate::ssa::id_hash::HashMap;

use crate::ast::{Ast, Expr};
use crate::ssa::{FuncId, Module, Type};
use crate::ssa_lower::declare_intrinsic;

pub(crate) struct FsIds {
    pub fs_read_file_sync: FuncId,
    pub fs_write_file_sync: FuncId,
    pub fs_exists_sync: FuncId,
    pub fs_append_file_sync: FuncId,
    pub fs_unlink_sync: FuncId,
    pub fs_mkdir_sync: FuncId,
    pub fs_readdir_sync: FuncId,
    pub fs_size_sync: FuncId,
}

pub(crate) fn declare(module: &mut Module, fn_table: &mut HashMap<String, FuncId>) -> FsIds {
    FsIds {
        fs_read_file_sync: declare_intrinsic(
            module,
            fn_table,
            "__torajs_fs_read_file_sync",
            &[Type::Str],
            Type::Str,
        ),
        fs_write_file_sync: declare_intrinsic(
            module,
            fn_table,
            "__torajs_fs_write_file_sync",
            &[Type::Str, Type::Str],
            Type::Void,
        ),
        fs_exists_sync: declare_intrinsic(
            module,
            fn_table,
            "__torajs_fs_exists_sync",
            &[Type::Str],
            Type::Bool,
        ),
        fs_append_file_sync: declare_intrinsic(
            module,
            fn_table,
            "__torajs_fs_append_file_sync",
            &[Type::Str, Type::Str],
            Type::Void,
        ),
        fs_unlink_sync: declare_intrinsic(
            module,
            fn_table,
            "__torajs_fs_unlink_sync",
            &[Type::Str],
            Type::Void,
        ),
        fs_mkdir_sync: declare_intrinsic(
            module,
            fn_table,
            "__torajs_fs_mkdir_sync",
            &[Type::Str],
            Type::Void,
        ),
        fs_readdir_sync: declare_intrinsic(
            module,
            fn_table,
            "__torajs_fs_readdir_sync",
            &[Type::Str],
            Type::Ptr,
        ),
        fs_size_sync: declare_intrinsic(
            module,
            fn_table,
            "__torajs_fs_size_sync",
            &[Type::Str],
            Type::I64,
        ),
    }
}

/// The errno-answering fs helpers the self-hosted module functions call
/// (`ast::module_passes::builtin_calls::self_hosted`), by name: `access`
/// (path, mode) → errno, 0 or -1 for a path holding a NUL; an errno's
/// libuv code and text; and a string as `util.inspect` spells it.
pub(crate) const ACCESS: &str = "__torajs_fs_access_errno";
pub(crate) const ERRNO_CODE: &str = "__torajs_fs_errno_code";
pub(crate) const ERRNO_TEXT: &str = "__torajs_fs_errno_text";
pub(crate) const INSPECT_STR: &str = "__torajs_fs_inspect_str";

/// Declares the errno-answering helpers for a program that reads the
/// `fs` runtime namespace.
pub(crate) fn declare_errno(
    module: &mut Module,
    fn_table: &mut HashMap<String, FuncId>,
    ast: &Ast,
) {
    let ns = crate::modules::load_builtin::RESERVED_FS;
    if !(ast.exprs.iter()).any(|e| matches!(e, Expr::Ident(n) if n == ns)) {
        return;
    }
    declare_intrinsic(module, fn_table, ACCESS, &[Type::Str, Type::I64], Type::I64);
    declare_intrinsic(module, fn_table, ERRNO_CODE, &[Type::I64], Type::Str);
    declare_intrinsic(module, fn_table, ERRNO_TEXT, &[Type::I64], Type::Str);
    declare_intrinsic(module, fn_table, INSPECT_STR, &[Type::Str], Type::Str);
}
