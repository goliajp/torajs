//! SD-4c-prereq+e7b — vtable-global (`__vtable_<C>`) runtime-exec probe.
//!
//! Codegen's `GlobalRef("__vtable_<C>")` resolves to the vtable's
//! base vaddr; runtime `__dispatch_<M>` indexes by method offset to
//! load the fn ptr and BLR's it. e7a wired emission of each
//! `LinkConfig.vtable_globals` entry as an `[N x ptr]` rodata block
//! sharing `__TEXT,__cstring` with `strings`, registered the sym
//! override, and resolved each slot through the effective sym table.
//!
//! r506: each slot is RELATIVE — `fn vaddr - table vaddr` — so the
//! ASLR slide cancels out of the arithmetic and the table needs no
//! `LC_DYLD_CHAINED_FIXUPS` entry (it stays in `__TEXT` rodata; the
//! e7b/e8 absolute-slot form needed a `__DATA_CONST` page for dyld to
//! stamp). The dispatch adds the table base back: `ADD x2, x1, x2`.
//!
//! Acceptance: `OK: link produced N bytes`; the resulting binary at
//! `/tmp/torajs_vtable_link` exits with **42** because `_main` does
//! `ADRP+ADD __vtable_A` → `LDR x2,[x1,#0]` → `ADD x2,x1,x2` →
//! `BR x2` → `_helper` sets x0 = 42 and `RET`s (no LR pushed by
//! `BR`, so `_helper`'s return lands in dyld's main wrapper, which
//! treats x0 as the exit code).
//!
//! Run: `cargo run --release -p torajs-link --example probe_vtable_link`
//! then `/tmp/torajs_vtable_link; echo "EXIT=$?"`.

use std::fs;

use torajs_codegen::frame::FrameLayout;
use torajs_link::symbol::lt::CompiledFunction;
use torajs_link::symbol::lt::{Reloc, RelocKind};

use torajs_link::link_config::{LinkConfig, UserVtableEntry};
use torajs_link::link_to_exec_with_archives;
use torajs_link::resolve::SymTable;
use torajs_link::symbol::{ProgramName, SsaName, entry, program_symbol};

fn build_helper() -> CompiledFunction {
    let movz_x0_42: [u8; 4] = [0x40, 0x05, 0x80, 0xD2];
    let ret: [u8; 4] = [0xC0, 0x03, 0x5F, 0xD6];
    let mut bytes = Vec::with_capacity(8);
    bytes.extend_from_slice(&movz_x0_42);
    bytes.extend_from_slice(&ret);
    CompiledFunction {
        name: program_symbol(ProgramName::Fn {
            name: SsaName::function(&torajs_core::ssa::Function::new(
                "_helper",
                torajs_core::ssa::Type::I64,
            )),
            local: false,
        }),
        bytes,
        relocs: Vec::new(),
        frame: FrameLayout::leaf_no_spill(),
        exported: false,
    }
}

/// _main loads `__vtable_A` base into x1, loads the first slot's
/// relative offset into x2, adds the base back, then tail-branches
/// there. Both the table and `_helper` slide together under ASLR,
/// so the sum is `_helper` regardless; it then exits 42.
fn build_main() -> CompiledFunction {
    let adrp_x1: [u8; 4] = [0x01, 0x00, 0x00, 0x90];
    let add_x1_pageoff: [u8; 4] = [0x21, 0x00, 0x00, 0x91];
    // LDR x2, [x1, #0] unsigned-offset 64-bit.
    let ldr_x2_x1: [u8; 4] = [0x22, 0x00, 0x40, 0xF9];
    // ADD x2, x1, x2 (shifted-register form, shift 0).
    let add_x2_x1_x2: [u8; 4] = [0x22, 0x00, 0x02, 0x8B];
    // BR x2 (unconditional indirect tail branch).
    let br_x2: [u8; 4] = [0x40, 0x00, 0x1F, 0xD6];

    let mut bytes: Vec<u8> = Vec::with_capacity(20);
    bytes.extend_from_slice(&adrp_x1); // @0   ← Page21
    bytes.extend_from_slice(&add_x1_pageoff); // @4   ← PageOff12
    bytes.extend_from_slice(&ldr_x2_x1); // @8   x2 = *(x1 + 0)  (relative)
    bytes.extend_from_slice(&add_x2_x1_x2); // @12  x2 = x1 + x2
    bytes.extend_from_slice(&br_x2); // @16  jump through x2

    CompiledFunction {
        name: entry::<torajs_link::format::MachO>(),
        bytes,
        relocs: vec![
            Reloc {
                byte_offset: 0,
                kind: RelocKind::Page21 {
                    target_sym: program_symbol(ProgramName::Vtable("A")).symbol().clone(),
                },
            },
            Reloc {
                byte_offset: 4,
                kind: RelocKind::PageOff12 {
                    target_sym: program_symbol(ProgramName::Vtable("A")).symbol().clone(),
                },
            },
        ],
        frame: FrameLayout::leaf_no_spill(),
        exported: false,
    }
}

fn main() {
    let cfg = LinkConfig {
        format: torajs_link::format::MachO::ARM64,
        user_loops: Default::default(),
        funcs: vec![build_main(), build_helper()],
        entry: entry::<torajs_link::format::MachO>().symbol().clone(),
        sym_table: SymTable::new(),
        codesign_ident: "tora".into(),
        dead_strip: false,
        strip_member_symbols: false,
        elidable_sites: Vec::new(),
        guarded_stubs: Vec::new(),
        image: torajs_rtimage::image::build(&[]).unwrap().into(),
        strings: Vec::new(),
        data_globals: Vec::new(),
        vtable_globals: vec![UserVtableEntry {
            sym: program_symbol(ProgramName::Vtable("A")),
            slot_fids: vec![Some(torajs_codegen::FuncId(1))],
        }],
        class_layouts: Vec::new(),
        force_emit_class_layouts_globals: false,
        fn_name_globals: Vec::new(),
        force_emit_fn_name_globals: false,
        class_names: Vec::new(),
        force_emit_class_names_globals: false,
        baked_regex_entries: Vec::new(),
    };

    match link_to_exec_with_archives(&cfg) {
        Ok(bytes) => {
            println!(
                "OK: link produced {} bytes — write to /tmp/torajs_vtable_link",
                bytes.len()
            );
            let path = "/tmp/torajs_vtable_link";
            fs::write(path, &bytes).expect("write");
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                let mut perms = fs::metadata(path).unwrap().permissions();
                perms.set_mode(0o755);
                fs::set_permissions(path, perms).unwrap();
            }
            eprintln!("binary at {path}");
        }
        Err(e) => {
            println!("ERR: {e:?}");
        }
    }
}
