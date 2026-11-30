//! With the `trap-note` feature, a SIGTRAP or SIGILL that ends `tr`
//! first writes one stderr line: the signal, its `si_code`, the
//! interrupted pc, the word there and the code it sits in (the program
//! `tr run` placed, the runtime image, tr's own text, the system's
//! shared cache, or `unknown`). The process then ends by the same
//! signal, as it would without the handler. Builds without the feature
//! (release, and a plain `cargo build`) do not compile this module.
//!
//! The handler reads only memory it knows is mapped readable, formats
//! by hand into a stack buffer, and calls nothing but `write`,
//! `sigaction`, `getpid` and `kill`. On arm64 macOS a `brk` and a
//! SIGTRAP sent by `kill` both arrive with `si_code` 0, a `udf` and a
//! sent SIGILL both with 2, so the word at the interrupted pc decides:
//! a `brk` or `udf` gets a `tr: trap` line and is left to run again
//! under the default action; anything else, a signal another process
//! sent included, gets a `tr: signal` line and is sent again to the
//! process, which ends by it as before.

use std::ffi::{c_int, c_void};
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

use crate::sys;

const SIGILL: c_int = 4;
const SIGTRAP: c_int = 5;
const SA_SIGINFO: c_int = 0x40;
/// `siginfo_t::si_code`, after `si_signo` and `si_errno`.
const SI_CODE: usize = 8;
/// `ucontext_t::uc_mcontext`, and in `__darwin_mcontext64` the
/// exception syndrome register and the pc.
const UC_MCONTEXT: usize = 48;
const MC_ESR: usize = 8;
const MC_PC: usize = 272;
/// In `__darwin_mcontext64` the thread state follows the 16-byte
/// exception state: `x[n]` at 16 + 8n, then fp, lr, sp, pc.
const MC_X8: usize = 80;
const MC_X9: usize = 88;
const MC_X19: usize = 168;
const MC_LR: usize = 256;
/// The registers a shared-cache line adds, in the order it writes them.
const REGS: [(&[u8], usize); 4] = [
    (b" lr=", MC_LR),
    (b" x19=", MC_X19),
    (b" x8=", MC_X8),
    (b" x9=", MC_X9),
];

static PROGRAM_AT: AtomicU64 = AtomicU64::new(0);
static IMAGE_AT: AtomicU64 = AtomicU64::new(0);
static IMAGE_END: AtomicU64 = AtomicU64::new(0);
static TEXT_AT: AtomicU64 = AtomicU64::new(0);
static TEXT_END: AtomicU64 = AtomicU64::new(0);
static CACHE_AT: AtomicU64 = AtomicU64::new(0);
static CACHE_END: AtomicU64 = AtomicU64::new(0);

unsafe extern "C" {
    fn write(fd: c_int, buf: *const c_void, n: usize) -> isize;
    fn kill(pid: c_int, sig: c_int) -> c_int;
    fn getpid() -> c_int;
    fn _dyld_get_shared_cache_range(len: *mut usize) -> *const c_void;
}

/// Record where `tr run` reserved the program window (`program_at` up
/// to the image) and the image (`image_len` bytes from `image_at`).
pub fn note_placement(program_at: u64, image_at: u64, image_len: u64) {
    IMAGE_END.store(image_at + image_len, Relaxed);
    IMAGE_AT.store(image_at, Relaxed);
    PROGRAM_AT.store(program_at, Relaxed);
}

#[used]
#[unsafe(link_section = "__DATA,__mod_init_func")]
static INSTALL: extern "C" fn() = install;

extern "C" fn install() {
    let header = &raw const sys::MH_EXECUTE_HEADER;
    // SAFETY: `_mh_execute_header` is this process's own mach header, mapped for
    // the process's whole life
    let text_len = unsafe { crate::image::main_text_vmsize(header) };
    TEXT_AT.store(header as u64, Relaxed);
    TEXT_END.store(header as u64 + text_len, Relaxed);
    let mut len = 0usize;
    // SAFETY: `len` is a writable `size_t`
    let cache = unsafe { _dyld_get_shared_cache_range(&mut len) } as u64;
    if cache != 0 {
        CACHE_AT.store(cache, Relaxed);
        CACHE_END.store(cache + len as u64, Relaxed);
    }
    let act = sys::SigAction {
        handler: on_signal as *const () as usize,
        mask: 0,
        flags: SA_SIGINFO,
    };
    for sig in [SIGTRAP, SIGILL] {
        // SAFETY: `act` is a complete `struct sigaction`, and a null old action is allowed
        unsafe { sys::sigaction(sig, &act, std::ptr::null_mut()) };
    }
}

/// Which mapped, readable code `pc` lies in, and that code's start.
fn region_of(pc: u64) -> Option<(&'static [u8], u64)> {
    let within = |at: &AtomicU64, end: u64| {
        let at = at.load(Relaxed);
        (at != 0 && (at..end).contains(&pc)).then_some(at)
    };
    let image_at = IMAGE_AT.load(Relaxed);
    if let Some(at) = within(&PROGRAM_AT, image_at) {
        return Some((b"program", at));
    }
    if let Some(at) = within(&IMAGE_AT, IMAGE_END.load(Relaxed)) {
        return Some((b"image", at));
    }
    if let Some(at) = within(&TEXT_AT, TEXT_END.load(Relaxed)) {
        return Some((b"tr", at));
    }
    within(&CACHE_AT, CACHE_END.load(Relaxed)).map(|at| (b"shared-cache" as &[u8], at))
}

/// What the word `insn` that `sig` interrupted is, when it is one that
/// traps; `ours` is whether it lies in torajs code (not the shared
/// cache) and does not follow a system call.
fn trap_kind(sig: c_int, insn: u32, ours: bool) -> Option<&'static [u8]> {
    if insn & 0xFFE0_001F == 0xD420_0000 {
        return Some(match (insn >> 5) & 0xFFFF {
            0xFD => b"brk#0xfd generated-unreachable",
            0x1 => b"brk#1",
            _ => b"brk",
        });
    }
    if insn >> 16 == 0 {
        return Some(b"udf");
    }
    // a stale instruction cache executes bytes other than the ones a load
    // reads back
    (sig == SIGILL && ours).then_some(b"insn-looks-valid" as &[u8])
}

/// One stderr line, built without allocating; what does not fit is cut.
struct Line {
    buf: [u8; 256],
    len: usize,
}

impl Line {
    fn put(&mut self, s: &[u8]) {
        for &b in s {
            if let Some(slot) = self.buf.get_mut(self.len) {
                *slot = b;
                self.len += 1;
            }
        }
    }

    fn hex(&mut self, v: u64) {
        self.put(b"0x");
        let digits = 64 - v.leading_zeros().min(60);
        let mut shift = digits.next_multiple_of(4);
        while shift > 0 {
            shift -= 4;
            let d = ((v >> shift) & 0xF) as u8;
            self.put(&[if d < 10 { b'0' + d } else { b'a' + d - 10 }]);
        }
    }
}

/// The code `pc` lies in, the word there when it was read, that word's
/// kind when it traps, and the label the line gives it.
type Classified = (
    Option<(&'static [u8], u64)>,
    Option<u32>,
    Option<&'static [u8]>,
    &'static [u8],
);

fn classify(sig: c_int, pc: u64) -> Classified {
    let region = region_of(pc);
    let mut insn = None;
    let mut trapped = None;
    let mut kind: &[u8] = b"unclassified";
    if let Some((name, at)) = region {
        if !pc.is_multiple_of(4) {
            kind = b"misaligned";
        } else {
            // SAFETY: `pc` is 4-aligned inside a mapping `region_of` knows is readable
            let word = unsafe { (pc as *const u32).read() };
            insn = Some(word);
            // a signal a thread sends itself arrives as its `kill` system call
            // returns, right after the `svc`
            let after_svc = pc > at && {
                // SAFETY: the word before `pc` lies in the same readable mapping
                let prev = unsafe { (pc as *const u32).sub(1).read() };
                prev & 0xFFE0_001F == 0xD400_0001
            };
            let ours = name != &b"shared-cache"[..] && !after_svc;
            trapped = trap_kind(sig, word, ours);
            if let Some(k) = trapped {
                kind = k;
            } else if after_svc {
                kind = b"after-svc";
            }
        }
    }
    (region, insn, trapped, kind)
}

/// The line for `sig` with `code` arriving at `pc`, and whether the
/// word there traps whenever it runs (`brk`, `udf`). `regs` holds the
/// interrupted lr, x19, x8 and x9; only a line for the shared cache
/// carries them, since nothing else names the caller there.
fn describe(sig: c_int, code: c_int, pc: u64, esr: u32, regs: [u64; 4]) -> (Line, bool) {
    let (region, insn, trapped, kind) = classify(sig, pc);
    let mut l = Line {
        buf: [0; 256],
        len: 0,
    };
    l.put(if trapped.is_some() {
        b"tr: trap "
    } else {
        b"tr: signal "
    });
    l.put(if sig == SIGTRAP {
        b"SIGTRAP"
    } else {
        b"SIGILL"
    });
    l.put(b" si_code=");
    l.hex(u64::from(code as u32));
    l.put(b" pc=");
    l.hex(pc);
    if let Some(word) = insn {
        l.put(b" insn=");
        l.hex(u64::from(word));
    }
    l.put(b" esr=");
    l.hex(u64::from(esr));
    l.put(b" ");
    l.put(kind);
    match region {
        Some((name, at)) => {
            l.put(b" in ");
            l.put(name);
            l.put(b"+");
            l.hex(pc - at);
            if name == &b"shared-cache"[..] {
                for ((label, _), v) in REGS.iter().zip(regs) {
                    l.put(label);
                    l.hex(v);
                }
            }
        }
        None => l.put(b" in unknown"),
    }
    l.put(b"\n");
    let again = trapped.is_some_and(|k| k != &b"insn-looks-valid"[..]);
    (l, again)
}

unsafe extern "C" fn on_signal(sig: c_int, info: *mut c_void, uc: *mut c_void) {
    // SAFETY: the kernel hands an `SA_SIGINFO` handler the signal's `siginfo_t` and
    // the interrupted context, whose machine context holds the exception state and
    // the thread state
    let (code, pc, esr, regs) = unsafe {
        let mc = uc.cast::<u8>().add(UC_MCONTEXT).cast::<*const u8>().read();
        (
            info.cast::<u8>().add(SI_CODE).cast::<c_int>().read(),
            mc.add(MC_PC).cast::<u64>().read(),
            mc.add(MC_ESR).cast::<u32>().read(),
            REGS.map(|(_, at)| mc.add(at).cast::<u64>().read()),
        )
    };
    let (l, traps_again) = describe(sig, code, pc, esr, regs);
    // SAFETY: the first `len` bytes of `buf` are initialized
    unsafe { write(2, l.buf.as_ptr().cast(), l.len) };
    let dfl = sys::SigAction {
        handler: sys::SIG_DFL,
        mask: 0,
        flags: 0,
    };
    // SAFETY: restoring the default action only changes this signal's disposition
    unsafe { sys::sigaction(sig, &dfl, std::ptr::null_mut()) };
    // a `brk` or `udf` runs again on return and ends the process with the
    // crash report pointing at it; anything else is sent again, stays
    // blocked until this handler returns, and then ends the process
    if !traps_again {
        // SAFETY: sends this process the signal it is already being ended by
        unsafe { kill(getpid(), sig) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::process::ExitStatusExt;
    use std::process::Command;

    unsafe extern "C" {
        fn dispatch_group_create() -> *mut c_void;
        fn dispatch_group_leave(group: *mut c_void);
    }

    #[test]
    fn trapping_words_are_named() {
        assert_eq!(
            trap_kind(SIGTRAP, 0xD420_1FA0, true),
            Some(&b"brk#0xfd generated-unreachable"[..])
        );
        assert_eq!(trap_kind(SIGTRAP, 0xD420_0020, false), Some(&b"brk#1"[..]));
        assert_eq!(trap_kind(SIGTRAP, 0xD420_0040, true), Some(&b"brk"[..]));
        assert_eq!(trap_kind(SIGILL, 0x0000_0000, true), Some(&b"udf"[..]));
        // `b.cc`, where `kill` returns in libSystem
        assert_eq!(trap_kind(SIGTRAP, 0x5400_0103, false), None);
        assert_eq!(trap_kind(SIGILL, 0x5400_0103, false), None);
        assert_eq!(
            trap_kind(SIGILL, 0x5400_0103, true),
            Some(&b"insn-looks-valid"[..])
        );
    }

    #[test]
    fn hex_has_no_leading_zeros() {
        let mut l = Line {
            buf: [0; 256],
            len: 0,
        };
        for v in [0, 0xa, 0x10, 0xd4201fa0, u64::MAX] {
            l.hex(v);
            l.put(b" ");
        }
        assert_eq!(
            &l.buf[..l.len],
            b"0x0 0xa 0x10 0xd4201fa0 0xffffffffffffffff "
        );
    }

    #[test]
    fn the_handler_is_installed_at_startup() {
        assert_ne!(TEXT_AT.load(Relaxed), 0);
        assert!(region_of(the_handler_is_installed_at_startup as *const () as u64).is_some());
    }

    /// Runs `mode` in a child copy of this test binary; answers the
    /// signal that ended it and its stderr.
    fn child(mode: &str) -> (Option<i32>, String) {
        let out = Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "trap_note::tests::child_body", "--nocapture"])
            .env("TORAJS_TRAP_NOTE_CHILD", mode)
            .output()
            .unwrap();
        (
            out.status.signal(),
            String::from_utf8_lossy(&out.stderr).into_owned(),
        )
    }

    /// The child's side of [`child`]; a no-op in a normal test run.
    #[test]
    fn child_body() {
        match std::env::var("TORAJS_TRAP_NOTE_CHILD").as_deref() {
            Ok("brk1") => unsafe { std::arch::asm!("brk #1") },
            Ok("brkfd") => unsafe { std::arch::asm!("brk #0xfd") },
            Ok("udf") => unsafe { std::arch::asm!(".inst 0x00000000") },
            Ok("kill-trap") => unsafe {
                kill(getpid(), SIGTRAP);
            },
            Ok("kill-ill") => unsafe {
                kill(getpid(), SIGILL);
            },
            // libdispatch stops a process that leaves a group it never
            // entered with a `brk` in the shared cache
            Ok("cache-brk") => unsafe {
                let (at, end) = (TEXT_AT.load(Relaxed), TEXT_END.load(Relaxed));
                eprintln!("text={at:#x}-{end:#x}");
                dispatch_group_leave(dispatch_group_create());
            },
            _ => return,
        }
        // a signal sent to the process may reach another thread a moment
        // later; one handled without ending the process lands here
        std::thread::sleep(std::time::Duration::from_secs(5));
        std::process::exit(7);
    }

    #[test]
    fn an_instruction_trap_writes_one_line_and_keeps_its_signal() {
        for (mode, sig, kind) in [
            ("brk1", 5, "brk#1"),
            ("brkfd", 5, "brk#0xfd generated-unreachable"),
            ("udf", 4, "udf"),
        ] {
            let (got, err) = child(mode);
            assert_eq!(got, Some(sig), "{mode}: {err}");
            let lines: Vec<&str> = err.lines().filter(|l| l.starts_with("tr: trap")).collect();
            assert_eq!(lines.len(), 1, "{mode}: {err}");
            assert!(lines[0].contains(kind), "{mode}: {err}");
            assert!(lines[0].contains(" in tr+0x"), "{mode}: {err}");
        }
    }

    #[test]
    fn a_sent_signal_writes_one_signal_line_and_keeps_its_signal() {
        for (mode, sig, name) in [("kill-trap", 5, "SIGTRAP"), ("kill-ill", 4, "SIGILL")] {
            let (got, err) = child(mode);
            assert_eq!(got, Some(sig), "{mode}: {err}");
            let lines: Vec<&str> = err.lines().filter(|l| l.starts_with("tr: ")).collect();
            assert_eq!(lines.len(), 1, "{mode}: {err}");
            assert!(
                lines[0].starts_with(&format!("tr: signal {name} si_code=")),
                "{mode}: {err}"
            );
            assert!(
                lines[0].contains(" after-svc in ") || lines[0].contains(" unclassified in "),
                "{mode}: {err}"
            );
        }
    }

    #[test]
    fn a_trap_in_the_shared_cache_is_named_there() {
        let (got, err) = child("cache-brk");
        assert_eq!(got, Some(5), "{err}");
        let lines: Vec<&str> = err.lines().filter(|l| l.starts_with("tr: ")).collect();
        assert_eq!(lines.len(), 1, "{err}");
        assert!(lines[0].starts_with("tr: trap SIGTRAP si_code="), "{err}");
        assert!(lines[0].contains(" in shared-cache+0x"), "{err}");
        let hex = |s: &str| u64::from_str_radix(s.strip_prefix("0x").unwrap(), 16).unwrap();
        let field = |name: &str| {
            let v = lines[0].split(' ').find_map(|f| f.strip_prefix(name));
            hex(v.unwrap_or_else(|| panic!("{name} missing: {err}")))
        };
        let lr = field("lr=");
        for name in ["x19=", "x8=", "x9="] {
            field(name);
        }
        // the child's own text lies elsewhere; it wrote where before trapping
        let text = err.lines().find_map(|l| l.strip_prefix("text=")).unwrap();
        let (at, end) = text.split_once('-').unwrap();
        let in_cache = (CACHE_AT.load(Relaxed)..CACHE_END.load(Relaxed)).contains(&lr);
        assert!(in_cache || (hex(at)..hex(end)).contains(&lr), "{err}");
    }

    #[test]
    fn a_shared_cache_line_ends_with_the_caller_registers() {
        let at = CACHE_AT.load(Relaxed);
        let pc = getpid as *const () as u64;
        assert!((at..CACHE_END.load(Relaxed)).contains(&pc));
        // SAFETY: `pc` and the word before it lie in the shared cache, mapped readable
        let (word, prev) = unsafe { ((pc as *const u32).read(), (pc as *const u32).sub(1).read()) };
        assert_eq!(trap_kind(SIGTRAP, word, false), None);
        let kind = if prev & 0xFFE0_001F == 0xD400_0001 {
            "after-svc"
        } else {
            "unclassified"
        };
        let (l, again) = describe(SIGTRAP, 0, pc, 0, [0x1a2b, 0, u64::MAX, 0x10]);
        assert!(!again);
        let want = format!(
            "tr: signal SIGTRAP si_code=0x0 pc={pc:#x} insn={word:#x} esr=0x0 {kind} \
             in shared-cache+{:#x} lr=0x1a2b x19=0x0 x8=0xffffffffffffffff x9=0x10\n",
            pc - at
        );
        assert_eq!(std::str::from_utf8(&l.buf[..l.len]).unwrap(), want);
    }

    #[test]
    fn a_line_for_tr_s_own_code_carries_no_registers() {
        let pc = a_line_for_tr_s_own_code_carries_no_registers as *const () as u64;
        let (l, _) = describe(SIGTRAP, 0, pc, 0, [1, 2, 3, 4]);
        let line = std::str::from_utf8(&l.buf[..l.len]).unwrap();
        assert!(line.contains(" in tr+0x"), "{line}");
        assert!(!line.contains(" lr="), "{line}");
        assert!(line.ends_with('\n'), "{line}");
    }

    #[test]
    fn a_pc_outside_known_code_is_not_read() {
        let (l, again) = describe(SIGTRAP, 0, 0x10, 0, [1, 2, 3, 4]);
        assert!(!again);
        assert_eq!(
            &l.buf[..l.len],
            b"tr: signal SIGTRAP si_code=0x0 pc=0x10 esr=0x0 unclassified in unknown\n"
        );
    }
}
