//! Resolution errors, one variant per Node error code.

use alloc::string::String;
use core::fmt;

/// Why a specifier did not resolve. [`ResolveError::code`] gives the
/// Node error code each variant stands for.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum ResolveError {
    /// `ERR_INVALID_MODULE_SPECIFIER`
    InvalidModuleSpecifier {
        /// The offending specifier or pattern match.
        specifier: String,
        /// What is wrong with it.
        reason: &'static str,
    },
    /// `ERR_INVALID_PACKAGE_CONFIG`
    InvalidPackageConfig {
        /// What is wrong with the `package.json`.
        reason: &'static str,
    },
    /// `ERR_INVALID_PACKAGE_TARGET`
    InvalidPackageTarget {
        /// The `exports` / `imports` key that was matched.
        key: String,
        /// The target that is not allowed.
        target: String,
    },
    /// `ERR_PACKAGE_PATH_NOT_EXPORTED`
    PackagePathNotExported {
        /// The requested subpath (`.` or `./x`).
        subpath: String,
    },
    /// `ERR_PACKAGE_IMPORT_NOT_DEFINED`
    PackageImportNotDefined {
        /// The `#` specifier.
        specifier: String,
    },
    /// `ERR_UNKNOWN_BUILTIN_MODULE`
    UnknownBuiltinModule {
        /// The name after `node:` that no builtin has.
        name: String,
    },
    /// `ERR_MODULE_NOT_FOUND`: no `node_modules` package has the name, or
    /// the file a package entry points to does not exist.
    ModuleNotFound {
        /// The specifier as written.
        specifier: String,
        /// The directory resolution started from.
        from: String,
    },
    /// `ERR_INVALID_FILE_URL_PATH`
    InvalidFileUrlPath {
        /// The URL path that has no file path.
        path: String,
        /// Why it has none.
        reason: &'static str,
    },
}

impl ResolveError {
    /// The Node error code (`ERR_PACKAGE_PATH_NOT_EXPORTED`, ...).
    pub fn code(&self) -> &'static str {
        match self {
            ResolveError::InvalidModuleSpecifier { .. } => "ERR_INVALID_MODULE_SPECIFIER",
            ResolveError::InvalidPackageConfig { .. } => "ERR_INVALID_PACKAGE_CONFIG",
            ResolveError::InvalidPackageTarget { .. } => "ERR_INVALID_PACKAGE_TARGET",
            ResolveError::PackagePathNotExported { .. } => "ERR_PACKAGE_PATH_NOT_EXPORTED",
            ResolveError::PackageImportNotDefined { .. } => "ERR_PACKAGE_IMPORT_NOT_DEFINED",
            ResolveError::UnknownBuiltinModule { .. } => "ERR_UNKNOWN_BUILTIN_MODULE",
            ResolveError::ModuleNotFound { .. } => "ERR_MODULE_NOT_FOUND",
            ResolveError::InvalidFileUrlPath { .. } => "ERR_INVALID_FILE_URL_PATH",
        }
    }
}

impl fmt::Display for ResolveError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ResolveError::InvalidModuleSpecifier { specifier, reason } => {
                write!(f, "invalid module specifier \"{specifier}\": {reason}")
            }
            ResolveError::InvalidPackageConfig { reason } => {
                write!(f, "invalid package configuration: {reason}")
            }
            ResolveError::InvalidPackageTarget { key, target } => {
                write!(f, "invalid target \"{target}\" for \"{key}\"")
            }
            ResolveError::PackagePathNotExported { subpath } => {
                write!(
                    f,
                    "package subpath \"{subpath}\" is not defined by \"exports\""
                )
            }
            ResolveError::PackageImportNotDefined { specifier } => {
                write!(f, "package import specifier \"{specifier}\" is not defined")
            }
            ResolveError::UnknownBuiltinModule { name } => {
                write!(f, "no such built-in module: node:{name}")
            }
            ResolveError::ModuleNotFound { specifier, from } => {
                write!(f, "cannot find module \"{specifier}\" from {from}")
            }
            ResolveError::InvalidFileUrlPath { path, reason } => {
                write!(f, "invalid file URL path \"{path}\": {reason}")
            }
        }
    }
}

impl core::error::Error for ResolveError {}
