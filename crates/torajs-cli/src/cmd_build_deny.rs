//! `--deny-net`: the capabilities a build leaves out, and the stubs
//! that leave them out.
//!
//! Each capability's host kernels are runtime entries named here. A
//! denied kernel the program calls gets a stub of the same name that
//! tail-branches into its refusal. A user definition wins symbol
//! resolution, so every caller, the program's or the runtime's own,
//! reaches the refusal and the kernel itself is stripped. An allowed
//! kernel is linked as it is: allowing costs no check. A program
//! linked against a runtime placed already (`tr run` in process) has
//! no member a stub could shadow; there the program's own references
//! to a denied kernel name its refusal instead, which reaches every
//! caller for the same reason the stubs below are offered only to a
//! program that names a kernel.
//!
//! Only the program calls a kernel today, so a program whose code
//! names none gets no stub: an offered stub's refusal would take part
//! in the link's elide judgment as if it were called, and keep runtime
//! text a program that never reaches it does not need. The test below
//! fails the day a runtime crate calls a kernel itself, since the
//! program's code would then no longer show every way in.

use torajs_codegen::frame::FrameLayout;
use torajs_link::format::ObjectFormat;
use torajs_link::link_config::{Guard, GuardedStub, StubCode};
use torajs_link::symbol::lt::CompiledFunction;
use torajs_link::symbol::lt::{CallTarget, RelocKind};
use torajs_link::symbol::{MachoName, StandIn, Symbol, c_symbol_static, stand_in};
use torajs_target::{Capability, CapabilitySet, Format, Target};
use torajs_unit_build::back::glue::Glue;

/// Each host kernel by the capability it exercises, with the entry
/// that refuses it. A socket's other kernels act on a handle only
/// listen and connect (and their byte-stream twins) hand out, so
/// refusing these refuses them.
const KERNELS: [(Capability, StandIn, MachoName); 9] = [
    (
        Capability::NetOut,
        StandIn::__torajs_fetch_sync,
        MachoName::literal("___torajs_fetch_not_capable"),
    ),
    // the refusal reads no argument, so it stands in for all three
    (
        Capability::NetOut,
        StandIn::__torajs_fetch_abortable,
        MachoName::literal("___torajs_fetch_not_capable"),
    ),
    (
        Capability::NetOut,
        StandIn::__torajs_fetch_response,
        MachoName::literal("___torajs_fetch_not_capable"),
    ),
    // no request was sent, so none is in flight to abort
    (
        Capability::NetOut,
        StandIn::__torajs_fetch_abort,
        MachoName::literal("___torajs_fetch_abort_not_capable"),
    ),
    (
        Capability::NetOut,
        StandIn::__torajs_fetch_body,
        MachoName::literal("___torajs_fetch_body_not_capable"),
    ),
    (
        Capability::NetListen,
        StandIn::__torajs_net_listen,
        MachoName::literal("___torajs_net_not_capable"),
    ),
    (
        Capability::NetOut,
        StandIn::__torajs_net_connect,
        MachoName::literal("___torajs_net_not_capable"),
    ),
    (
        Capability::NetListen,
        StandIn::__torajs_net_stream_listen,
        MachoName::literal("___torajs_net_not_capable"),
    ),
    (
        Capability::NetOut,
        StandIn::__torajs_net_stream_connect,
        MachoName::literal("___torajs_net_not_capable"),
    ),
];

/// What `--deny-net` leaves out.
pub(crate) const DENY_NET: CapabilitySet =
    CapabilitySet::of(Capability::NetOut).with(Capability::NetListen);

/// Takes `--deny-net` at `args[*i]`, adding it to `deny`.
pub(crate) fn take_deny(args: &[String], i: &mut usize, deny: &mut CapabilitySet) -> bool {
    if args.get(*i).map(String::as_str) != Some("--deny-net") {
        return false;
    }
    *deny = deny.union(DENY_NET);
    *i += 1;
    true
}

/// The link passes a stub takes the kernel's place through, each by
/// the environment variable that turns it off (`0`, for A/B pricing):
/// the dead-strip, which runs the elide judgment, and the judgment,
/// which applies the stubs.
const LINK_PASSES: [&str; 2] = ["TORAJS_LINK_DEADSTRIP", "TORAJS_LINK_ELIDE"];

/// Why `deny` cannot hold in this build, if it cannot: with a link
/// pass a stub needs turned off, the kernel itself would link and the
/// capability would be granted silently. `var` reads the environment.
fn passes_off(
    deny: CapabilitySet,
    var: impl Fn(&str) -> Option<std::ffi::OsString>,
) -> Result<(), String> {
    if deny.is_empty() {
        return Ok(());
    }
    match LINK_PASSES
        .iter()
        .find(|v| var(v).is_some_and(|x| x == "0"))
    {
        Some(v) => Err(format!(
            "`--deny-net` relies on the link's dead-strip and elide passes, \
             and {v}=0 turns one off; unset it to build without network access"
        )),
        None => Ok(()),
    }
}

/// [`passes_off`] against this process's environment.
pub(crate) fn link_passes_on(deny: CapabilitySet) -> Result<(), String> {
    passes_off(deny, |v| std::env::var_os(v))
}

/// Why `deny` cannot hold for `target`, if it cannot: a PE link writes
/// no stub, so a denied kernel would link as it is and the capability
/// would be granted silently, refused only by that runtime's sockets
/// failing with `ENOSYS`, not by `NotCapable`.
pub(crate) fn format_places_stubs(deny: CapabilitySet, target: Target) -> Result<(), String> {
    if deny.is_empty() || target.format() != Format::Pe {
        return Ok(());
    }
    Err(format!(
        "`--deny-net` is not available for `{target}`: a PE link places no stub \
         that refuses the network kernels, so fetch would not reject with \
         NotCapable (that runtime has no network yet; its socket calls fail \
         with ENOSYS); build without it"
    ))
}

/// Whether some fn in `funcs` names `sym` in a reloc.
fn named(funcs: &[CompiledFunction], sym: &Symbol) -> bool {
    (funcs.iter().flat_map(|f| &f.relocs)).any(|r| match &r.kind {
        RelocKind::CallSite {
            target: CallTarget::Extern(name),
        } => name == sym,
        RelocKind::CallSite { .. } => false,
        RelocKind::Page21 { target_sym }
        | RelocKind::PageOff12 { target_sym }
        | RelocKind::Pc32 { target_sym }
        | RelocKind::AbsPtr64 { target_sym } => target_sym == sym,
    })
}

/// One guarded stub per kernel of a capability in `deny` that the
/// user fns `funcs` name, its names spelled with the format's symbol
/// prefix `p`: the instruction set's tail jump, so the arguments pass
/// through to the refusal. Nothing denied, nothing scanned.
pub(crate) fn deny_stubs<F: ObjectFormat, I: Glue>(
    deny: CapabilitySet,
    funcs: &[CompiledFunction],
) -> Vec<GuardedStub> {
    if deny.is_empty() {
        return Vec::new();
    }
    (KERNELS.iter())
        .map(|(c, kernel, refusal)| (c, *kernel, c_symbol_static::<F>((*kernel).into()), refusal))
        .filter(|(c, _, kernel, _)| deny.contains(**c) && named(funcs, kernel))
        .map(|(_, kernel, _, refusal)| {
            let (bytes, relocs) = I::tail_jump(c_symbol_static::<F>(*refusal));
            let code = StubCode {
                bytes,
                relocs,
                frame: FrameLayout::leaf_no_spill(),
            };
            GuardedStub::new(stand_in::<F>(kernel), code, Guard::Symbols(Vec::new()))
        })
        .collect()
}

/// The name `kind` reaches, if it names one.
fn target_mut(kind: &mut RelocKind) -> Option<&mut Symbol> {
    match kind {
        RelocKind::CallSite {
            target: CallTarget::Extern(name),
        } => Some(name),
        RelocKind::CallSite { .. } => None,
        RelocKind::Page21 { target_sym }
        | RelocKind::PageOff12 { target_sym }
        | RelocKind::Pc32 { target_sym }
        | RelocKind::AbsPtr64 { target_sym } => Some(target_sym),
    }
}

/// [`deny_stubs`] for a runtime placed already: every reloc in the
/// user fns `funcs` that names a kernel of a capability in `deny`
/// names its refusal instead.
pub(crate) fn retarget_denied<F: ObjectFormat>(
    deny: CapabilitySet,
    funcs: &mut [CompiledFunction],
) {
    if deny.is_empty() {
        return;
    }
    for (_, kernel, refusal) in KERNELS.iter().filter(|(c, _, _)| deny.contains(*c)) {
        let (kernel, refusal) = (
            c_symbol_static::<F>((*kernel).into()),
            c_symbol_static::<F>(*refusal),
        );
        for r in funcs.iter_mut().flat_map(|f| &mut f.relocs) {
            if let Some(t) = target_mut(&mut r.kind)
                && *t == kernel
            {
                t.clone_from(&refusal);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use torajs_codegen::isa::{Arm64, X86_64};
    use torajs_link::symbol::lt::Reloc;

    fn args(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn deny_net_leaves_out_both_network_capabilities() {
        let a = args(&["--deny-net", "x.ts"]);
        let (mut i, mut deny) = (0, CapabilitySet::empty());
        assert!(take_deny(&a, &mut i, &mut deny));
        assert_eq!((i, deny.to_string().as_str()), (1, "net-out,net-listen"));
        assert!(!take_deny(&a, &mut i, &mut deny));
        assert_eq!(i, 1);
    }

    fn env<'a>(set: &'a [(&str, &str)]) -> impl Fn(&str) -> Option<std::ffi::OsString> + 'a {
        move |v| (set.iter().find(|(k, _)| *k == v)).map(|(_, x)| (*x).into())
    }

    #[test]
    fn deny_with_a_link_pass_off_is_an_error() {
        assert!(passes_off(DENY_NET, env(&[])).is_ok());
        assert!(passes_off(DENY_NET, env(&[("TORAJS_LINK_ELIDE", "1")])).is_ok());
        let off = [("TORAJS_LINK_ELIDE", "0")];
        let e = passes_off(DENY_NET, env(&off)).unwrap_err();
        assert!(e.contains("TORAJS_LINK_ELIDE=0"), "{e}");
        let off = [("TORAJS_LINK_DEADSTRIP", "0")];
        let e = passes_off(DENY_NET, env(&off)).unwrap_err();
        assert!(e.contains("TORAJS_LINK_DEADSTRIP=0"), "{e}");
        // nothing denied, nothing to keep
        assert!(passes_off(CapabilitySet::empty(), env(&off)).is_ok());
    }

    #[test]
    fn deny_on_a_pe_target_is_an_error() {
        let pe = Target::parse("x86_64-pc-windows-msvc").unwrap();
        let e = format_places_stubs(DENY_NET, pe).unwrap_err();
        assert!(e.contains("x86_64-pc-windows-msvc"), "{e}");
        assert!(format_places_stubs(CapabilitySet::empty(), pe).is_ok());
        for triple in ["aarch64-apple-darwin", "x86_64-unknown-linux-musl"] {
            let t = Target::parse(triple).unwrap();
            assert!(format_places_stubs(DENY_NET, t).is_ok(), "{triple}");
        }
    }

    fn caller_of(sym: &str) -> Vec<CompiledFunction> {
        vec![CompiledFunction {
            name: torajs_unit_build::back::synthesize::user_main(),
            bytes: vec![0; 4],
            relocs: vec![Reloc {
                byte_offset: 0,
                kind: RelocKind::CallSite {
                    target: CallTarget::Extern(torajs_link::symbol::c_symbol::<
                        torajs_link::format::Elf64,
                    >(sym)),
                },
            }],
            frame: FrameLayout::leaf_no_spill(),
            exported: false,
        }]
    }

    #[test]
    fn nothing_denied_or_nothing_called_offers_no_stub() {
        let calls = caller_of("___torajs_fetch_sync");
        assert!(
            deny_stubs::<torajs_link::format::MachO, Arm64>(CapabilitySet::empty(), &calls)
                .is_empty()
        );
        let other = CapabilitySet::all().difference(DENY_NET);
        assert!(deny_stubs::<torajs_link::format::MachO, Arm64>(other, &calls).is_empty());
        let elsewhere = caller_of("___torajs_str_concat");
        assert!(deny_stubs::<torajs_link::format::MachO, Arm64>(DENY_NET, &elsewhere).is_empty());
    }

    #[test]
    fn a_denied_kernel_branches_to_its_refusal() {
        let stubs = deny_stubs::<torajs_link::format::MachO, Arm64>(
            DENY_NET,
            &caller_of("___torajs_fetch_sync"),
        );
        assert_eq!(stubs.len(), 1);
        let s = &stubs[0];
        assert_eq!(s.sym.spelled(), "___torajs_fetch_sync");
        assert_eq!(s.code.bytes, [0x00, 0x00, 0x00, 0x14]);
        assert!(matches!(&*s.guard, Guard::Symbols(v) if v.is_empty()));
        assert!(matches!(
            &s.code.relocs[..],
            [Reloc { byte_offset: 0, kind: RelocKind::CallSite { target: CallTarget::Extern(t) } }]
                if t.spelled() == "___torajs_fetch_not_capable"
        ));
        // x86-64: `jmp rel32`, its field after the opcode holding the -4 addend
        let s = &deny_stubs::<torajs_link::format::Elf64, X86_64>(
            DENY_NET,
            &caller_of("__torajs_fetch_sync"),
        )[0];
        assert_eq!(s.code.bytes, [0xE9, 0xFC, 0xFF, 0xFF, 0xFF]);
        assert!(matches!(&s.code.relocs[..], [Reloc { byte_offset: 1, .. }]));
    }

    #[test]
    fn a_placed_runtime_calls_the_refusal_only_when_denied() {
        let mut calls = caller_of("___torajs_fetch_sync");
        retarget_denied::<torajs_link::format::MachO>(
            CapabilitySet::all().difference(DENY_NET),
            &mut calls,
        );
        assert!(named(
            &calls,
            &torajs_link::symbol::c_symbol::<torajs_link::format::Elf64>("___torajs_fetch_sync")
        ));
        retarget_denied::<torajs_link::format::MachO>(DENY_NET, &mut calls);
        assert!(!named(
            &calls,
            &torajs_link::symbol::c_symbol::<torajs_link::format::Elf64>("___torajs_fetch_sync")
        ));
        assert!(named(
            &calls,
            &torajs_link::symbol::c_symbol::<torajs_link::format::Elf64>(
                "___torajs_fetch_not_capable"
            )
        ));
        let mut elsewhere = caller_of("___torajs_str_concat");
        retarget_denied::<torajs_link::format::MachO>(DENY_NET, &mut elsewhere);
        assert!(named(
            &elsewhere,
            &torajs_link::symbol::c_symbol::<torajs_link::format::Elf64>("___torajs_str_concat")
        ));
    }

    /// Every source file under `dir`, recursively.
    fn sources(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
        for e in std::fs::read_dir(dir).unwrap() {
            let p = e.unwrap().path();
            if p.is_dir() {
                sources(&p, out);
            } else if p.extension().is_some_and(|x| x == "rs") {
                out.push(p);
            }
        }
    }

    /// The stubs are offered only to a program whose code calls a
    /// kernel, which covers every way in only while no runtime crate
    /// calls one: the compiler declares a kernel and its own crate
    /// defines it, and nothing else may name it.
    #[test]
    fn only_the_program_calls_a_kernel() {
        let allowed = ["torajs-core", "torajs-cli", "torajs-fetch", "torajs-net-rt"];
        let callers = naming(&allowed, &KERNELS.map(|(_, kernel, _)| kernel.c_name()));
        assert!(
            callers.is_empty(),
            "a runtime crate names a host kernel: {callers:?}"
        );
    }

    /// The kernel reaches the network only through the host's HTTP GET
    /// entry, so a denied kernel denies the capability only while no
    /// other crate calls the host for it.
    #[test]
    fn only_the_kernel_reaches_the_host_network() {
        // spelled in two halves so this file does not name it
        let host_get = ["http", "_get"].concat();
        let callers = naming(&["torajs-syscall", "torajs-fetch"], &[&host_get]);
        assert!(
            callers.is_empty(),
            "a crate other than the kernel's calls the host network: {callers:?}"
        );
    }

    /// A socket is opened only by the listen and connect kernels, so
    /// refusing them denies both capabilities only while no other
    /// crate opens one.
    #[test]
    fn only_the_socket_kernels_open_a_socket() {
        // spelled in two halves so this file does not name it
        let open = ["socket", "_tcp_v4"].concat();
        let callers = naming(&["torajs-syscall", "torajs-net-rt"], &[&open]);
        assert!(
            callers.is_empty(),
            "a crate other than the socket kernels' opens a socket: {callers:?}"
        );
    }

    #[test]
    fn listening_and_connecting_are_refused_by_their_own_capability() {
        let kernels = ["___torajs_net_listen", "___torajs_net_connect"];
        let calls: Vec<_> = kernels.iter().flat_map(|k| caller_of(k)).collect();
        let refused = |deny| {
            let stubs = deny_stubs::<torajs_link::format::MachO, Arm64>(deny, &calls);
            (stubs.iter())
                .map(|s| s.sym.spelled().to_string())
                .collect::<Vec<_>>()
        };
        let listen = CapabilitySet::of(Capability::NetListen);
        assert_eq!(refused(listen), ["___torajs_net_listen"]);
        let out = CapabilitySet::of(Capability::NetOut);
        assert_eq!(refused(out), ["___torajs_net_connect"]);
        assert_eq!(refused(DENY_NET).len(), 2);
        let mut placed = calls.clone();
        retarget_denied::<torajs_link::format::MachO>(listen, &mut placed);
        assert!(!named(
            &placed,
            &torajs_link::symbol::c_symbol::<torajs_link::format::Elf64>("___torajs_net_listen")
        ));
        assert!(named(
            &placed,
            &torajs_link::symbol::c_symbol::<torajs_link::format::Elf64>("___torajs_net_connect")
        ));
        assert!(named(
            &placed,
            &torajs_link::symbol::c_symbol::<torajs_link::format::Elf64>(
                "___torajs_net_not_capable"
            )
        ));
    }

    /// The sources of every crate not in `allowed` that name any of
    /// `syms`.
    fn naming(allowed: &[&str], syms: &[&str]) -> Vec<String> {
        let crates = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
        let mut files = Vec::new();
        for e in std::fs::read_dir(&crates).unwrap() {
            let dir = e.unwrap().path();
            let name = dir.file_name().unwrap().to_str().unwrap().to_string();
            if !allowed.contains(&name.as_str()) && dir.join("src").is_dir() {
                sources(&dir.join("src"), &mut files);
            }
        }
        assert!(files.len() > 100, "found {} sources", files.len());
        // a crate's own tests may drive the syscall layer directly; what
        // has to stay out is code that can reach a product
        let product = |f: &std::path::PathBuf| {
            !f.components().any(|c| c.as_os_str() == "tests") && !f.ends_with("tests.rs")
        };
        (files.iter())
            .filter(|f| product(f))
            .filter(|f| {
                let text = std::fs::read_to_string(f).unwrap();
                let is_roster = f.ends_with("torajs-link/src/symbol/stand_in.rs");
                let mut in_roster = false;
                text.lines().any(|line| {
                    let trimmed = line.trim();
                    if is_roster && trimmed == "stand_ins! {" {
                        in_roster = true;
                    } else if trimmed == "}" {
                        in_roster = false;
                    }
                    // A stand-in declaration makes a name available; it has no call site.
                    let roster_entry = in_roster
                        && trimmed
                            .strip_suffix(',')
                            .is_some_and(|entry| syms.contains(&entry));
                    !roster_entry && syms.iter().any(|symbol| line.contains(symbol))
                })
            })
            .map(|f| f.display().to_string())
            .collect()
    }
}
