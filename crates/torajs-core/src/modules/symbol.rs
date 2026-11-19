//! Symbol names of module-owned code: one spelling for every module,
//! whether a precompiled unit or a file of the program.
//!
//! A module is named by its identity string, in one of two forms:
//!
//! - a builtin module is `builtin:<name>`, the name as the module table
//!   spells it (`builtin:internal/buffer` keeps its `/`), case kept;
//! - a file module is its path relative to the build's base directory
//!   (see [`file_identity`]); the stdin entry is [`STDIN`].
//!
//! The identity maps to a [`ModuleKey`]: a human-readable stem and the
//! first eight bytes of the identity's SHA-256. A module's own names
//! are `__tm.<stem>.<hex>.<local name>`; the names a module exposes in
//! a fixed role (its init, a class's init, an accessor) are
//! `__tmr.<stem>.<hex>.<role>`. The stem is only for people reading a
//! symbol table; the hash is what keeps two modules apart.
//!
//! A role name that the compiler spells in synthesized source, where it
//! must lex as one JavaScript identifier, takes the identifier form
//! `__tmi$<stem>$<hex>$<role>` instead: `$` separates the parts since a
//! stem never holds one, and no part is empty, so the form never holds
//! the `$$` that marks a monomorphized name.

use std::path::{Component, Path};

/// Head of a module's own symbol.
pub const LOCAL_HEAD: &str = "__tm.";
/// Head of a symbol a module exposes in a fixed role.
pub const MEMBER_HEAD: &str = "__tmr.";
/// Head of a role name in the identifier form.
pub const IDENT_HEAD: &str = "__tmi$";
/// Identity of the module read from stdin.
pub const STDIN: &str = "[stdin]";

const BUILTIN: &str = "builtin:";
const HEX: &[u8; 16] = b"0123456789abcdef";

/// `builtin:<name>`, the name as given.
pub fn builtin_identity(name: &str) -> String {
    format!("{BUILTIN}{name}")
}

/// The name of a builtin identity; `None` when `identity` does not start
/// with `builtin:`.
pub fn builtin_name(identity: &str) -> Option<&str> {
    identity.strip_prefix(BUILTIN)
}

/// The identity of the file `module` relative to `base_dir`.
///
/// Both are absolute paths the caller has already canonicalized; this
/// reads nothing from the file system. The components the two share
/// from the root are dropped, each remaining component of `base_dir`
/// becomes `..`, and the components are joined with `/` on every host.
/// A result that does not start with `..` gets `./` in front. Case is
/// kept as the paths give it, and so is the extension (`a.ts` and
/// `a.js` are two modules). With no common root (two Windows drives)
/// the identity is `module` itself, separators written `/`. A component
/// that is not valid UTF-8 is an error: a lossy spelling would give two
/// paths one identity.
pub fn file_identity(module: &Path, base_dir: &Path) -> Result<String, String> {
    let m: Vec<Component> = module.components().collect();
    let b: Vec<Component> = base_dir.components().collect();
    let shared = m.iter().zip(&b).take_while(|(x, y)| x == y).count();
    if shared == 0 {
        let s = utf8(module.as_os_str(), module)?;
        return Ok(s.replace('\\', "/"));
    }
    let mut parts: Vec<&str> = vec![".."; b.len() - shared];
    for c in &m[shared..] {
        parts.push(utf8(c.as_os_str(), module)?);
    }
    let joined = parts.join("/");
    if joined.starts_with("..") {
        Ok(joined)
    } else {
        Ok(format!("./{joined}"))
    }
}

fn utf8<'a>(s: &'a std::ffi::OsStr, whole: &Path) -> Result<&'a str, String> {
    s.to_str()
        .ok_or_else(|| format!("module path {} is not valid UTF-8", whole.display()))
}

/// A module's symbol key: its stem and the first eight bytes of the
/// SHA-256 of its identity.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ModuleKey {
    stem: String,
    hash: [u8; 8],
}

impl ModuleKey {
    /// The key of `identity`.
    ///
    /// The hash is bytes 0..8 of `sha256(identity as UTF-8)`, in that
    /// order; [`hex`](Self::hex) writes each as two lowercase digits
    /// (read as an integer, it is big-endian).
    ///
    /// The stem: drop a trailing `#<form>`; take what follows the last
    /// `/`, or with no `/` what follows the first `:`; drop the last
    /// `.` and what follows it, unless that `.` starts the segment (as
    /// `Path::file_stem`); write each byte outside `[A-Za-z0-9_]` as
    /// `_`, a multi-byte character one `_` per byte; an empty stem is
    /// `_`. It is never cut short.
    pub fn of(identity: &str) -> ModuleKey {
        let digest = torajs_crypto::sha2::sha256(identity.as_bytes());
        let mut hash = [0u8; 8];
        hash.copy_from_slice(&digest[..8]);
        ModuleKey {
            stem: stem(identity),
            hash,
        }
    }

    /// The hash as 16 lowercase hex digits.
    pub fn hex(&self) -> String {
        let mut s = String::with_capacity(16);
        for b in self.hash {
            s.push(HEX[usize::from(b >> 4)] as char);
            s.push(HEX[usize::from(b & 15)] as char);
        }
        s
    }

    /// `__tm.<stem>.<hex>.<name>`.
    pub fn local(&self, name: &str) -> String {
        format!("{LOCAL_HEAD}{}.{}.{name}", self.stem, self.hex())
    }

    /// `__tmr.<stem>.<hex>.<role>`.
    pub fn member(&self, role: &str) -> String {
        format!("{MEMBER_HEAD}{}.{}.{role}", self.stem, self.hex())
    }

    /// `__tmi$<stem>$<hex>$<role>`: the role name as one JavaScript
    /// identifier. `role` is non-empty and `[A-Za-z0-9_]` only.
    pub fn ident(&self, role: &str) -> String {
        format!("{IDENT_HEAD}{}${}${role}", self.stem, self.hex())
    }

    /// The local name when `symbol` is one of this key's `__tm` names.
    pub fn local_of<'a>(&self, symbol: &'a str) -> Option<&'a str> {
        self.rest(symbol.strip_prefix(LOCAL_HEAD)?, '.')
    }

    /// The role when `symbol` is one of this key's `__tmr` names.
    pub fn member_of<'a>(&self, symbol: &'a str) -> Option<&'a str> {
        self.rest(symbol.strip_prefix(MEMBER_HEAD)?, '.')
    }

    /// The role when `symbol` is one of this key's identifier-form names.
    pub fn ident_of<'a>(&self, symbol: &'a str) -> Option<&'a str> {
        self.rest(symbol.strip_prefix(IDENT_HEAD)?, '$')
    }

    fn rest<'a>(&self, s: &'a str, sep: char) -> Option<&'a str> {
        let s = s.strip_prefix(self.stem.as_str())?.strip_prefix(sep)?;
        let digits = s.as_bytes().get(..16)?;
        let same = self.hash.iter().enumerate().all(|(i, b)| {
            digits[2 * i] == HEX[usize::from(b >> 4)]
                && digits[2 * i + 1] == HEX[usize::from(b & 15)]
        });
        if !same {
            return None;
        }
        let rest = s[16..].strip_prefix(sep)?;
        (!rest.is_empty()).then_some(rest)
    }
}

fn stem(identity: &str) -> String {
    let body = match identity.rfind('#') {
        Some(i) if !identity[i..].contains('/') => &identity[..i],
        _ => identity,
    };
    let seg = match body.rfind('/') {
        Some(i) => &body[i + 1..],
        None => body.split_once(':').map_or(body, |(_, s)| s),
    };
    let seg = match seg.rfind('.') {
        Some(i) if i > 0 => &seg[..i],
        _ => seg,
    };
    let out: String = seg
        .bytes()
        .map(|b| {
            if b.is_ascii_alphanumeric() || b == b'_' {
                b as char
            } else {
                '_'
            }
        })
        .collect();
    if out.is_empty() { "_".into() } else { out }
}

/// A module symbol split into its parts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Parsed<'a> {
    /// a role name (`__tmr.` or `__tmi$`) rather than a local one
    pub member: bool,
    /// the identifier form `__tmi$`; `member` holds too
    pub ident: bool,
    /// non-empty, `[A-Za-z0-9_]` only
    pub stem: &'a str,
    /// exactly 16 lowercase hex digits
    pub hex: &'a str,
    /// the local name or role, non-empty; may itself hold `.`, except
    /// in the identifier form, where it is `[A-Za-z0-9_]` only
    pub rest: &'a str,
}

/// Splits a module symbol, in any of its three forms; `None` for any
/// other name.
pub fn parse(symbol: &str) -> Option<Parsed<'_>> {
    let (member, ident, sep, s) = if let Some(s) = symbol.strip_prefix(MEMBER_HEAD) {
        (true, false, '.', s)
    } else if let Some(s) = symbol.strip_prefix(IDENT_HEAD) {
        (true, true, '$', s)
    } else {
        (false, false, '.', symbol.strip_prefix(LOCAL_HEAD)?)
    };
    let (stem, s) = s.split_once(sep)?;
    let (hex, rest) = s.split_once(sep)?;
    let word = |b: u8| b.is_ascii_alphanumeric() || b == b'_';
    let stem_ok = !stem.is_empty() && stem.bytes().all(word);
    let hex_ok = hex.len() == 16 && hex.bytes().all(|b| HEX.contains(&b));
    let rest_ok = !rest.is_empty() && (!ident || rest.bytes().all(word));
    (stem_ok && hex_ok && rest_ok).then_some(Parsed {
        member,
        ident,
        stem,
        hex,
        rest,
    })
}

/// The keys handed out so far, each with the identity that claimed it.
#[derive(Debug, Default)]
pub struct Keys(Vec<(ModuleKey, String)>);

impl Keys {
    /// The key of `identity`. The same identity may claim again; a
    /// different identity whose key (stem and hash) is already taken is
    /// an error.
    pub fn claim(&mut self, identity: &str) -> Result<ModuleKey, String> {
        let key = ModuleKey::of(identity);
        if let Some((k, owner)) = self.0.iter().find(|(k, _)| *k == key) {
            if owner == identity {
                return Ok(k.clone());
            }
            return Err(format!(
                "modules {owner} and {identity} need the same symbol key {}.{}",
                key.stem,
                key.hex()
            ));
        }
        self.0.push((key.clone(), identity.to_owned()));
        Ok(key)
    }
}

#[cfg(test)]
mod tests;
