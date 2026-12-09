//! Identities of objects addressed by SSA global references.

use std::borrow::Cow;

use super::FuncId;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum GlobalTarget {
    Data(String),
    Vtable(String),
    ThenTwins,
    FrameDesc(u32),
    Runtime(RuntimeStatic),
    BakedRegex(u32),
    RegexImage(u32),
    FnCell { of: String, naked: bool },
    FnAddr(FuncId),
    BoxedEntry(FuncId),
}

impl GlobalTarget {
    pub fn legacy_name(&self) -> Cow<'_, str> {
        match self {
            Self::Data(name) => Cow::Borrowed(name),
            Self::Vtable(class) => format!("__vtable_{class}").into(),
            Self::ThenTwins => Cow::Borrowed("__torajs_then_twins"),
            Self::FrameDesc(index) => format!("__frame_desc_{index}").into(),
            Self::Runtime(slot) => Cow::Borrowed(slot.macho_name()),
            Self::BakedRegex(index) => format!("___torajs_baked_regex_{index}").into(),
            Self::RegexImage(index) => format!("__torajs_regex_image_{index}").into(),
            Self::FnCell { of, naked } => Self::fn_cell_legacy_name(of, *naked).into(),
            Self::FnAddr(id) => format!("__torajs_fn_{}", id.0).into(),
            Self::BoxedEntry(id) => format!("__torajs_boxed_{}", id.0).into(),
        }
    }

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
    ThrowActive,
    WeakrefActive,
    TailArgv,
    TailEntry,
    TailEntryOwn,
    TailMethod,
    TailMethodShim,
    UndefCell,
    StrUndefCell,
    SubstrUndefCell,
    Latin1TrimWs,
    BuiltinProtoSlots,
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
