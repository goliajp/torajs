//! The newtype ids the IR names its values, blocks, functions and
//! interned tables by.

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ValueId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct BlockId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct FuncId(pub u32);

pub use super::id_hash::FnTable;

/// A function's name. A runtime intrinsic's is the literal it was
/// declared with, borrowed rather than copied: a build declares about a
/// thousand of them. Reads as a `str` either way.
#[derive(Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct FnName(std::borrow::Cow<'static, str>);

impl FnName {
    pub const fn from_static(name: &'static str) -> FnName {
        FnName(std::borrow::Cow::Borrowed(name))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl std::ops::Deref for FnName {
    type Target = str;

    fn deref(&self) -> &str {
        &self.0
    }
}

impl From<String> for FnName {
    fn from(name: String) -> FnName {
        FnName(std::borrow::Cow::Owned(name))
    }
}

impl From<&str> for FnName {
    fn from(name: &str) -> FnName {
        FnName(std::borrow::Cow::Owned(name.to_string()))
    }
}

impl From<&String> for FnName {
    fn from(name: &String) -> FnName {
        FnName(std::borrow::Cow::Owned(name.clone()))
    }
}

impl From<FnName> for String {
    fn from(name: FnName) -> String {
        name.0.into_owned()
    }
}

impl std::fmt::Debug for FnName {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Debug::fmt(&*self.0, f)
    }
}

impl std::fmt::Display for FnName {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl PartialEq<str> for FnName {
    fn eq(&self, other: &str) -> bool {
        *self.0 == *other
    }
}

impl PartialEq<&str> for FnName {
    fn eq(&self, other: &&str) -> bool {
        *self.0 == **other
    }
}

impl PartialEq<String> for FnName {
    fn eq(&self, other: &String) -> bool {
        *self.0 == **other
    }
}

impl std::borrow::Borrow<str> for FnName {
    fn borrow(&self) -> &str {
        &self.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct StringId(pub u32);

/// Index into `Module.struct_layouts`. Two `StructId`s compare equal iff
/// they refer to the same interned layout (i.e. structurally equal types).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct StructId(pub u32);

/// Index into `Module.arr_layouts`. Each entry holds one `Array<T>`
/// instantiation's element type. Two `ArrId`s compare equal iff they
/// refer to the same element type.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ArrId(pub u32);

/// Index into `Module.signatures`. Each entry holds one fn-pointer
/// signature `(Vec<param_types>, ret_type)`. Two `SigId`s compare equal
/// iff their signatures are identical. M2 Phase B Stage 2.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SigId(pub u32);
