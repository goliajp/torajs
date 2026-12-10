//! Identities of objects addressed by SSA global references.

use std::borrow::Cow;

use super::FuncId;

/// A data global of a module: its index in `Module::data_globals`. Two
/// data globals of one name are two ids; nothing makes an id from a
/// name but the lowering's table of source bindings.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct DataId(pub u32);

impl DataId {
    /// What a program's link spells in front of the index: no source
    /// name, runtime name or other program name starts with `%`.
    pub const LINK_PREFIX: &str = "%%data.";

    pub fn index(self) -> usize {
        self.0 as usize
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum GlobalTarget {
    /// a binding's slot
    Data(DataId),
    Vtable(String),
    ThenTwins,
    FrameDesc(u32),
    Runtime(RuntimeStatic),
    BakedRegex(u32),
    RegexImage(u32),
    /// a function-value cell (`DataGlobalKind::FnCell`)
    FnCell(DataId),
    FnAddr(FuncId),
    BoxedEntry(FuncId),
}

impl GlobalTarget {
    /// The data global this addresses, a binding's slot or a
    /// function-value cell.
    pub fn data_id(&self) -> Option<DataId> {
        match self {
            Self::Data(id) | Self::FnCell(id) => Some(*id),
            _ => None,
        }
    }

    /// The name this kind of target went by; a data global has none,
    /// its id is all that tells it from another.
    pub fn legacy_name(&self) -> Option<Cow<'_, str>> {
        Some(match self {
            Self::Data(_) | Self::FnCell(_) => return None,
            Self::Vtable(class) => format!("__vtable_{class}").into(),
            Self::ThenTwins => Cow::Borrowed("__torajs_then_twins"),
            Self::FrameDesc(index) => format!("__frame_desc_{index}").into(),
            Self::Runtime(slot) => Cow::Borrowed(slot.macho_name()),
            Self::BakedRegex(index) => format!("___torajs_baked_regex_{index}").into(),
            Self::RegexImage(index) => format!("__torajs_regex_image_{index}").into(),
            Self::FnAddr(id) => format!("__torajs_fn_{}", id.0).into(),
            Self::BoxedEntry(id) => format!("__torajs_boxed_{}", id.0).into(),
        })
    }

    /// The display name of a function-value cell's data global.
    pub(crate) fn fn_cell_legacy_name(of: &str, naked: bool) -> String {
        let prefix = if naked {
            "__fncell_naked_"
        } else {
            "__fncell_"
        };
        format!("{prefix}{of}")
    }
}

#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash)]
pub enum RuntimeStatic {
    /// torajs-throw's in-flight-throw flag, read inline after every
    /// call that may raise
    ThrowActive,
    /// torajs-rc's count of live WeakRef observers, read inline before
    /// a class instance dies
    WeakrefActive,
    /// the argv a tail-position any call stores its arguments in, and
    /// the resolvers it calls through their addresses
    TailArgv,
    TailEntry,
    TailEntryOwn,
    /// a tail-position method call's resolver, and the shim that makes
    /// the ordinary call when the resolver found nothing to enter
    TailMethod,
    TailMethodShim,
    /// the immortal `undefined` cells of torajs-rc (an `any` / object
    /// slot), torajs-collections (a Str slot) and torajs-str (a Substr
    /// slot), compared against by address
    UndefCell,
    StrUndefCell,
    SubstrUndefCell,
    /// torajs-str's Latin-1 whitespace table the inline trim scan reads
    Latin1TrimWs,
    /// torajs-rc's builtin prototype slots, one pointer per tag, 0
    /// until the singleton is minted
    BuiltinProtoSlots,
    /// torajs-rc's class-touched table, one u32 of bits per class tag
    ClassTouched,
}

impl RuntimeStatic {
    pub const ALL: [Self; 13] = [
        Self::ThrowActive,
        Self::WeakrefActive,
        Self::TailArgv,
        Self::TailEntry,
        Self::TailEntryOwn,
        Self::TailMethod,
        Self::TailMethodShim,
        Self::UndefCell,
        Self::StrUndefCell,
        Self::SubstrUndefCell,
        Self::Latin1TrimWs,
        Self::BuiltinProtoSlots,
        Self::ClassTouched,
    ];

    pub const fn macho_name(self) -> &'static str {
        match self {
            Self::ThrowActive => "___torajs_throw_active",
            Self::WeakrefActive => "___torajs_weakref_active",
            Self::TailArgv => "___torajs_tail_argv",
            Self::TailEntry => "___torajs_any_tail_entry",
            Self::TailEntryOwn => "___torajs_any_tail_entry_own",
            Self::TailMethod => "___torajs_any_tail_method",
            Self::TailMethodShim => "___torajs_any_tail_method_shim",
            Self::UndefCell => "___TORAJS_UNDEF_CELL",
            Self::StrUndefCell => "___TORAJS_STR_UNDEF_CELL",
            Self::SubstrUndefCell => "___TORAJS_SUBSTR_UNDEF_CELL",
            Self::Latin1TrimWs => "___TORAJS_LATIN1_TRIM_WS",
            Self::BuiltinProtoSlots => "___torajs_builtin_proto_slots",
            Self::ClassTouched => "___torajs_class_touched",
        }
    }
}
