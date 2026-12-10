//! TLV link probe: a `_main` that calls `_probe_tlv` (a member reading
//! and writing thread-locals) from the archives given after the output
//! path, linked through `link_to_exec_with_archives`; the exit status is
//! what `_probe_tlv` returns.
//!
//! Run: `cargo run --release -p torajs-link --example probe_tlv_link -- <out> <lib.a>...`

use torajs_link::symbol::{ProgramName, SsaName, c_symbol, entry, program_symbol};

use std::fs;
use std::path::PathBuf;

use torajs_codegen::frame::FrameLayout;
use torajs_link::symbol::lt::CompiledFunction;
use torajs_link::symbol::lt::{CallTarget, Reloc, RelocKind};

use torajs_link::link_config::LinkConfig;
use torajs_link::link_to_exec_with_archives;
use torajs_link::resolve::SymTable;

fn fn_calls_extern_then_returns(name: &str, extern_name: &str) -> CompiledFunction {
    let stp_pre: [u8; 4] = [0xFD, 0x7B, 0xBF, 0xA9];
    let bl_placeholder: [u8; 4] = [0x00, 0x00, 0x00, 0x94];
    let ldp_post: [u8; 4] = [0xFD, 0x7B, 0xC1, 0xA8];
    let ret: [u8; 4] = [0xC0, 0x03, 0x5F, 0xD6];
    let mut bytes = Vec::with_capacity(16);
    bytes.extend_from_slice(&stp_pre);
    bytes.extend_from_slice(&bl_placeholder);
    bytes.extend_from_slice(&ldp_post);
    bytes.extend_from_slice(&ret);
    CompiledFunction {
        name: program_symbol(ProgramName::Fn {
            name: SsaName::function(&torajs_core::ssa::Function::new(
                name,
                torajs_core::ssa::Type::I64,
            )),
            local: false,
        }),
        bytes,
        relocs: vec![Reloc {
            byte_offset: 4,
            kind: RelocKind::CallSite {
                target: CallTarget::Extern(c_symbol::<torajs_link::format::MachO>(
                    torajs_link::format::c_name(extern_name),
                )),
            },
        }],
        frame: FrameLayout::leaf_no_spill(),
        exported: false,
    }
}

fn main() {
    let mut args = std::env::args().skip(1);
    let out = PathBuf::from(args.next().expect("output path"));
    let archives: Vec<Vec<u8>> = args.map(|a| fs::read(a).expect("read archive")).collect();
    let borrowed: Vec<&[u8]> = archives.iter().map(Vec::as_slice).collect();
    let image = torajs_rtimage::image::build(&borrowed).expect("build image");
    let cfg = LinkConfig {
        format: torajs_link::format::MachO::ARM64,
        user_loops: Default::default(),
        funcs: vec![fn_calls_extern_then_returns("_main", "_probe_tlv")],
        entry: entry::<torajs_link::format::MachO>().symbol().clone(),
        sym_table: SymTable::new(),
        codesign_ident: "tora".into(),
        dead_strip: false,
        strip_member_symbols: false,
        elidable_sites: Vec::new(),
        guarded_stubs: Vec::new(),
        image: image.into(),
        strings: Vec::new(),
        data_globals: Vec::new(),
        vtable_globals: Vec::new(),
        class_layouts: Vec::new(),
        force_emit_class_layouts_globals: false,
        fn_name_globals: Vec::new(),
        force_emit_fn_name_globals: false,
        class_names: Vec::new(),
        force_emit_class_names_globals: false,
        baked_regex_entries: Vec::new(),
    };
    let bytes = link_to_exec_with_archives(&cfg).expect("link");
    fs::write(&out, &bytes).expect("write");
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(&out, fs::Permissions::from_mode(0o755)).expect("chmod");
    eprintln!("{} bytes at {}", bytes.len(), out.display());
}
