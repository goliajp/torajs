//! Module specifier resolution for JavaScript and TypeScript, without
//! dependencies and without touching a file system.
//!
//! The crate implements the parts of resolution that are pure data:
//!
//! | item | what it does | follows |
//! |---|---|---|
//! | [`Specifier::parse`] | relative / absolute / `#` / URL / builtin / package | Node `ESM_RESOLVE`, `PACKAGE_RESOLVE` steps 1–7 |
//! | [`resolve_exports`] | a package subpath through `"exports"` | Node `PACKAGE_EXPORTS_RESOLVE` |
//! | [`resolve_imports`] | a `#` specifier through `"imports"` | Node `PACKAGE_IMPORTS_RESOLVE` |
//! | [`pattern_key_compare`] | ordering of `*` pattern keys | Node `PATTERN_KEY_COMPARE` |
//! | [`url_path_to_file_path`] | a resolved target to a file path | WHATWG URL + Node `fileURLToPath` (POSIX) |
//! | [`resolve_file`] | extension and `index` probing | Bun's resolver |
//! | [`Resolver`] | packages in `node_modules`, self-reference, `#` imports, `"main"` | Node `PACKAGE_RESOLVE`, `LOOKUP_PACKAGE_SCOPE`; Bun where they differ |
//! | [`PackageJson`], [`json`] | an order-preserving `package.json` reader | RFC 8259, `JSON.parse` key order |
//! | [`Tsconfig`] | `compilerOptions.paths` and `extends` from a `tsconfig.json` | TypeScript `paths`; Bun where they differ |
//!
//! Anything that needs a file system takes it from the caller:
//! [`resolve_file`] through an `is_file` callback, [`Resolver`] through
//! a [`FileSystem`].
//!
//! # Example
//!
//! ```
//! use torajs_resolve::{PackageJson, Resolved, Specifier, resolve_exports};
//!
//! let Specifier::Bare { name, subpath } = Specifier::parse("lib/feature").unwrap() else {
//!     unreachable!()
//! };
//! assert_eq!(name, "lib");
//! let pkg = PackageJson::parse(r#"{
//!     "exports": { "./*": { "module-sync": "./esm/*.js", "require": "./cjs/*.cjs" } }
//! }"#).unwrap();
//! let target = resolve_exports(pkg.exports().unwrap(), &subpath.to_key(), &["module-sync"]).unwrap();
//! assert_eq!(target, Resolved::Path("./esm/feature.js".into()));
//! ```

#![no_std]
#![forbid(unsafe_code)]

extern crate alloc;

mod error;
pub mod json;
mod package;
mod package_json;
mod path;
mod segment;
mod specifier;
mod target;
mod tsconfig_paths;

pub use error::ResolveError;
pub use package::{FileSystem, Module, Resolver};
pub use package_json::{PackageJson, PackageType};
pub use path::{
    EXTENSIONS, MAIN_FIELD_EXTENSIONS, NODE_MODULES_EXTENSIONS, resolve_file, rewritten_extensions,
    url_path_to_file_path,
};
pub use specifier::{
    BUILTINS, SCHEME_ONLY_BUILTINS, Specifier, Subpath, is_builtin, is_builtin_without_scheme,
};
pub use target::{Resolved, pattern_key_compare, resolve_exports, resolve_imports};
pub use tsconfig_paths::{Tsconfig, TsconfigPaths};
