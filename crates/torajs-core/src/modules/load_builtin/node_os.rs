//! The source of the built-in `os` module on a POSIX host: `EOL`,
//! `devNull`, `constants` (`signals`, `priority`), `arch`, `platform`,
//! `type`, `release`, `version`, `machine`, `hostname`, `homedir`,
//! `tmpdir`, `endianness`, `cpus`, `availableParallelism`, `totalmem`,
//! `freemem`, `uptime`, `loadavg` and `userInfo`, written in TypeScript
//! over two runtime kernels and compiled with the program that imports
//! it. The default export is the module object.
//! Not provided: `networkInterfaces`, `getPriority`, `setPriority`,
//! `constants.errno` and `constants.dlopen`. `userInfo`, and `homedir`
//! without `HOME`, throw Node's `ERR_SYSTEM_ERROR` when the effective
//! user has no account entry. On Linux the entry is read from
//! `/etc/passwd` only, not through NSS: the static target links no
//! libc, so accounts kept in LDAP or systemd-homed are not found.

pub(super) const SRC: &str = r#"export interface CpuInfo {
  model: string;
  speed: number;
  times: { user: number; nice: number; sys: number; idle: number; irq: number };
}

export interface UserInfo {
  uid: number;
  gid: number;
  username: string;
  homedir: string;
  shell: string;
}

export const EOL: string = "\n";
export const devNull: string = "/dev/null";

export function arch(): string {
  return __torajs_os_text(5);
}

export function platform(): string {
  return __torajs_os_text(6);
}

function __type(): string {
  return __torajs_os_text(0);
}

export function release(): string {
  return __torajs_os_text(1);
}

export function version(): string {
  return __torajs_os_text(2);
}

export function machine(): string {
  return __torajs_os_text(3);
}

export function hostname(): string {
  return __torajs_os_text(4);
}

// libuv's `uv_os_homedir`: `HOME` even when empty, else the account's
// directory
export function homedir(): string {
  const home = process.env.HOME;
  return home !== undefined ? home : __account("uv_os_homedir").homedir;
}

export function tmpdir(): string {
  let path = process.env.TMPDIR || process.env.TMP || process.env.TEMP || "/tmp";
  if (path.length > 1 && path.endsWith("/")) path = path.slice(0, -1);
  return path;
}

export function endianness(): string {
  return "LE";
}

export function totalmem(): number {
  return __torajs_os_number(0, 0);
}

export function freemem(): number {
  return __torajs_os_number(1, 0);
}

export function uptime(): number {
  return __torajs_os_number(2, 0);
}

export function availableParallelism(): number {
  return __torajs_os_number(3, 0);
}

export function loadavg(): number[] {
  return [__torajs_os_number(4, 0), __torajs_os_number(4, 1), __torajs_os_number(4, 2)];
}

// one line per CPU, read from one snapshot: speed, user, nice, sys,
// idle and irq, then the model, split by tabs
export function cpus(): CpuInfo[] {
  const out: CpuInfo[] = [];
  const table = __torajs_os_text(7);
  if (table.length === 0) return out;
  for (const line of table.split("\n")) {
    const f = line.split("\t");
    out.push({
      model: f.slice(6).join("\t"),
      speed: Number(f[0]),
      times: {
        user: Number(f[1]),
        nice: Number(f[2]),
        sys: Number(f[3]),
        idle: Number(f[4]),
        irq: Number(f[5]),
      },
    });
  }
  return out;
}

// Node's `ERR_SYSTEM_ERROR`, for the one failure this module reports:
// the effective user has no account entry
class __SystemError extends Error {
  code: string;
  info: { errno: number; code: string; message: string; syscall: string };
  errno: number;
  syscall: string;
  constructor(syscall: string) {
    super("A system error occurred: " + syscall + " returned ENOENT (no such file or directory)");
    this.name = "SystemError";
    this.code = "ERR_SYSTEM_ERROR";
    this.info = { errno: -2, code: "ENOENT", message: "no such file or directory", syscall: syscall };
    this.errno = -2;
    this.syscall = syscall;
  }
  toString(): string {
    return this.name + " [" + this.code + "]: " + this.message;
  }
}

// the effective user's account entry; `syscall` names the libuv call
// Node reports when there is none
function __account(syscall: string): UserInfo {
  if (__torajs_os_number(7, 0) === 0) throw new __SystemError(syscall);
  return {
    uid: __torajs_os_number(5, 0),
    gid: __torajs_os_number(6, 0),
    username: __torajs_os_text(8),
    homedir: __torajs_os_text(10),
    shell: __torajs_os_text(9),
  };
}

export function userInfo(): UserInfo {
  return __account("uv_os_get_passwd");
}

// signal numbers differ between Darwin and Linux; each table lists its
// names in the order Node does
function __signals(): Record<string, number> {
  if (__torajs_os_text(6) === "darwin") {
    return {
      SIGHUP: 1, SIGINT: 2, SIGQUIT: 3, SIGILL: 4, SIGTRAP: 5, SIGABRT: 6,
      SIGIOT: 6, SIGBUS: 10, SIGFPE: 8, SIGKILL: 9, SIGUSR1: 30, SIGSEGV: 11,
      SIGUSR2: 31, SIGPIPE: 13, SIGALRM: 14, SIGTERM: 15, SIGCHLD: 20,
      SIGCONT: 19, SIGSTOP: 17, SIGTSTP: 18, SIGTTIN: 21, SIGTTOU: 22,
      SIGURG: 16, SIGXCPU: 24, SIGXFSZ: 25, SIGVTALRM: 26, SIGPROF: 27,
      SIGWINCH: 28, SIGIO: 23, SIGINFO: 29, SIGSYS: 12,
    };
  }
  return {
    SIGHUP: 1, SIGINT: 2, SIGQUIT: 3, SIGILL: 4, SIGTRAP: 5, SIGABRT: 6,
    SIGIOT: 6, SIGBUS: 7, SIGFPE: 8, SIGKILL: 9, SIGUSR1: 10, SIGSEGV: 11,
    SIGUSR2: 12, SIGPIPE: 13, SIGALRM: 14, SIGTERM: 15, SIGCHLD: 17,
    SIGSTKFLT: 16, SIGCONT: 18, SIGSTOP: 19, SIGTSTP: 20, SIGTTIN: 21,
    SIGTTOU: 22, SIGURG: 23, SIGXCPU: 24, SIGXFSZ: 25, SIGVTALRM: 26,
    SIGPROF: 27, SIGWINCH: 28, SIGIO: 29, SIGPOLL: 29, SIGPWR: 30, SIGSYS: 31,
  };
}

export const constants = {
  signals: __signals(),
  priority: {
    PRIORITY_LOW: 19,
    PRIORITY_BELOW_NORMAL: 10,
    PRIORITY_NORMAL: 0,
    PRIORITY_ABOVE_NORMAL: -7,
    PRIORITY_HIGH: -14,
    PRIORITY_HIGHEST: -20,
  },
};

const __os = {
  EOL,
  arch,
  availableParallelism,
  constants,
  cpus,
  devNull,
  endianness,
  freemem,
  homedir,
  hostname,
  loadavg,
  machine,
  platform,
  release,
  tmpdir,
  totalmem,
  type: __type,
  uptime,
  userInfo,
  version,
};

export { __type as type };
export default __os;
"#;
