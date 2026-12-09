//! The unit rows a data global, a frame and a target turn into.

use torajs_core::ssa::Type;
use torajs_unit as fmt;

use crate::emit_rows::Rows;

pub(super) fn data_global(rows: &mut Rows, name: String, ty: Type) -> fmt::DataGlobal {
    let (size, align) = match ty {
        Type::Void => panic!("a data global of type void"),
        Type::I32 => (4, 4),
        _ => (8, 8),
    };
    fmt::DataGlobal {
        name,
        size,
        align,
        init: Vec::new(),
        ty: Some(rows.ty(&format!("{ty:?}"))),
    }
}

pub(super) fn frame(f: &torajs_codegen::frame::FrameLayout) -> fmt::Frame {
    fmt::Frame {
        alloca_bytes: f.alloca_bytes,
        callee_saved_gpr_mask: f.callee_saved_gpr_mask,
        callee_saved_fpr_mask: f.callee_saved_fpr_mask,
        fpr_save_bytes: f.fpr_save_bytes,
        uses_calls: f.uses_calls,
        zeroed: f.zeroed.map(|g| u32::from(g.number())),
        in_slots: f.in_slots,
        pops: f.pops,
    }
}

pub(super) fn isa(t: torajs_target::Target) -> fmt::Isa {
    match t.isa() {
        torajs_target::Isa::Aarch64 => fmt::Isa::Aarch64,
        torajs_target::Isa::X86_64 => fmt::Isa::X86_64,
        torajs_target::Isa::Wasm32 => fmt::Isa::Wasm32,
    }
}

pub(super) fn format(t: torajs_target::Target) -> fmt::Format {
    match t.format() {
        torajs_target::Format::MachO => fmt::Format::MachO,
        torajs_target::Format::Elf64 => fmt::Format::Elf64,
        torajs_target::Format::Pe => fmt::Format::Pe,
        torajs_target::Format::WasmComponent => fmt::Format::WasmComponent,
    }
}
