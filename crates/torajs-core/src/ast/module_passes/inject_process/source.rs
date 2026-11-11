//! The TypeScript the pass injects: the object over the shapes the
//! lowering knows ([`SRC`]), and the members a program that reaches one
//! of `ext::MEMBERS` gets in place of its plain `exit` ([`EXT_MEMBERS`],
//! [`EXT_FNS`]).

pub(super) const SRC: &str = r#"
class __ProcessStdout {
  write(s: string): boolean {
    return __torajs_process.stdout.write(s);
  }
}
class __ProcessStderr {
  write(s: string): boolean {
    return __torajs_process.stderr.write(s);
  }
}
class __ProcessStdin {}
const __process_env_vars: Record<string, string | undefined> = {};
{
  const kv: string[] = __torajs_process_env_pairs();
  for (let i = 0; i < kv.length; i += 2) {
    __process_env_vars[kv[i]] = kv[i + 1];
  }
}
const __process_env: Record<string, string | undefined> = new Proxy(__process_env_vars, {
  set(vars: any, name: any, value: any): boolean {
    vars[name] = String(value);
    return true;
  },
});
class __Process {
  argv: string[] = __torajs_process.argv;
  platform: string = __torajs_process.platform;
  env: Record<string, string | undefined> = __process_env;
  stdout: __ProcessStdout = new __ProcessStdout();
  stderr: __ProcessStderr = new __ProcessStderr();
  stdin: __ProcessStdin = new __ProcessStdin();
  cwd(): string {
    return __torajs_process.cwd();
  }
  exit(code: number): void {
    __torajs_process.exit(code);
  }
}
const __process_value: __Process = new __Process();
"#;

/// The base source's `exit`, which [`EXT_MEMBERS`] replaces.
pub(super) const PLAIN_EXIT: &str =
    "  exit(code: number): void {\n    __torajs_process.exit(code);\n  }\n";

// `exit()` and `exit(undefined)` differ: only the call with an argument
// sets `exitCode`, as Node's does
pub(super) const EXT_MEMBERS: &str = r#"  get exitCode(): number | undefined {
    return __process_exit_code;
  }
  set exitCode(code: number | string | null | undefined) {
    __process_exit_code = __process_code_of(code);
  }
  execArgv: string[] = [];
  get pid(): number {
    return __torajs_procx_number(0, 0, 0);
  }
  get execPath(): string {
    return __torajs_procx_text(0);
  }
  exit(...code: (number | string | null | undefined)[]): void {
    if (code.length !== 0) __process_exit_code = __process_code_of(code[0]);
    __torajs_process_end(0);
  }
  kill(pid: number, signal?: string | number): boolean {
    if (typeof signal === "number" && signal === Math.trunc(signal) && signal >= -2147483648 && signal <= 2147483647) {
      return __process_kill(pid, signal);
    }
    return __process_kill(pid, __process_signal(signal || "SIGTERM"));
  }
  on(event: string, listener: (...args: any[]) => void): __Process {
    __process_listen(event, listener, false, false);
    return this;
  }
  addListener(event: string, listener: (...args: any[]) => void): __Process {
    __process_listen(event, listener, false, false);
    return this;
  }
  prependListener(event: string, listener: (...args: any[]) => void): __Process {
    __process_listen(event, listener, false, true);
    return this;
  }
  once(event: string, listener: (...args: any[]) => void): __Process {
    __process_listen(event, listener, true, false);
    return this;
  }
  prependOnceListener(event: string, listener: (...args: any[]) => void): __Process {
    __process_listen(event, listener, true, true);
    return this;
  }
  off(event: string, listener: (...args: any[]) => void): __Process {
    __process_unlisten(event, listener);
    return this;
  }
  removeListener(event: string, listener: (...args: any[]) => void): __Process {
    __process_unlisten(event, listener);
    return this;
  }
  removeAllListeners(event?: string): __Process {
    if (event !== undefined) {
      __process_unlisten_all(event);
      return this;
    }
    for (const name of Array.from(__process_events.keys())) {
      if (name !== "removeListener") __process_unlisten_all(name);
    }
    __process_unlisten_all("removeListener");
    return this;
  }
  emit(event: string, ...args: any[]): boolean {
    return __process_emit(event, args);
  }
  listeners(event: string): ((...args: any[]) => void)[] {
    return __process_list(event).map((l: __ProcessListener) => l.fn);
  }
  listenerCount(event: string): number {
    return __process_list(event).length;
  }
  nextTick(callback: (...args: any[]) => void, ...args: any[]): void {
    __torajs_next_tick((): void => callback(...args));
  }
"#;

// every event's listeners live in one table, whatever the name: an
// event tr never emits itself (a custom one, `warning`) is one only
// `emit` reaches, which is what Node does for it too
pub(super) const EXT_FNS: &str = r#"
class __ProcessListener {
  fn: (...args: any[]) => void;
  once: boolean;
  constructor(fn: (...args: any[]) => void, once: boolean) {
    this.fn = fn;
    this.once = once;
  }
}
// Node's own `warning` listener, which writes the warning to stderr;
// the first one it writes also says how to trace it
function __process_on_warning(warning: any): void {
  if (!(warning instanceof Error)) return;
  const code: any = (warning as any).code;
  const tag = code === undefined || code === null || code === "" ? "" : "[" + String(code) + "] ";
  let msg = "(node:" + __torajs_procx_number(0, 0, 0) + ") " + tag + String(warning);
  const detail: any = (warning as any).detail;
  if (typeof detail === "string") msg += "\n" + detail;
  if (!__process_trace_hint_shown) {
    __process_trace_hint_shown = true;
    const flag = warning.name === "DeprecationWarning" ? "--trace-deprecation" : "--trace-warnings";
    const path: string = __torajs_process.argv[0];
    let argv0 = path.slice(path.lastIndexOf("/") + 1);
    if (argv0.endsWith(".exe")) argv0 = argv0.slice(0, argv0.length - 4);
    msg += "\n(Use `" + argv0 + " " + flag + " ...` to show where the warning was created)";
  }
  __torajs_process.stderr.write(msg + "\n");
}
const __process_events: Map<string, __ProcessListener[]> = new Map<string, __ProcessListener[]>([
  ["warning", [new __ProcessListener(__process_on_warning, false)]],
]);
let __process_exit_code: number | undefined = undefined;
let __process_exiting: boolean = false;
let __process_before_exit_done: boolean = false;
let __process_trace_hint_shown: boolean = false;
class __ProcessTypeError extends TypeError {
  code: string;
  constructor(code: string, message: string) {
    super(message);
    this.name = "TypeError";
    this.code = code;
  }
}
class __ProcessRangeError extends RangeError {
  code: string;
  constructor(message: string) {
    super(message);
    this.name = "RangeError";
    this.code = "ERR_OUT_OF_RANGE";
  }
}
// Node's own errors read as `Error [CODE]: message`
class __ProcessUnhandledError extends Error {
  code: string = "ERR_UNHANDLED_ERROR";
  context: any;
  constructor(context: any) {
    super("Unhandled error. (" + __process_inspect(context, 0) + ")");
    this.context = context;
  }
  toString(): string {
    return this.name + " [" + this.code + "]: " + this.message;
  }
}
class __ProcessErrnoError extends Error {
  errno: number;
  code: string;
  syscall: string;
  constructor(errno: number, syscall: string) {
    const code = errno === 1 ? "EPERM" : errno === 3 ? "ESRCH" : errno === 22 ? "EINVAL" : "UNKNOWN";
    super(syscall + " " + code);
    this.errno = -errno;
    this.code = code;
    this.syscall = syscall;
  }
}
// the listeners of `event`, the table's own array
function __process_list(event: string): __ProcessListener[] {
  const had = __process_events.get(event);
  if (had !== undefined) return had;
  const made: __ProcessListener[] = [];
  __process_events.set(event, made);
  return made;
}
// no host signal reaches a listener yet, and the uncaught-throw and
// rejection exits do not run these listeners: one added for them
// throws rather than never runs
function __process_listen(event: string, listener: (...args: any[]) => void, once: boolean, front: boolean): void {
  if (
    Object.hasOwn(__process_signals(), event) ||
    event === "uncaughtException" ||
    event === "uncaughtExceptionMonitor" ||
    event === "unhandledRejection" ||
    event === "rejectionHandled"
  ) {
    throw new Error("process.on(\"" + event + "\"): this event is not supported yet");
  }
  if (__process_list("newListener").length !== 0) __process_emit("newListener", [event, listener]);
  const entry = new __ProcessListener(listener, once);
  if (front) __process_list(event).unshift(entry);
  else __process_list(event).push(entry);
}
// the last one added of `listener` leaves
function __process_unlisten(event: string, listener: (...args: any[]) => void): void {
  const list = __process_list(event);
  for (let i = list.length - 1; i >= 0; i--) {
    if (list[i].fn === listener) {
      __process_unlisten_at(event, list, i);
      return;
    }
  }
}
// the entry at `i` of `event`'s `list` leaves, and `removeListener` says so
function __process_unlisten_at(event: string, list: __ProcessListener[], i: number): void {
  const listener = list[i].fn;
  list.splice(i, 1);
  if (__process_list("removeListener").length !== 0) __process_emit("removeListener", [event, listener]);
}
// the last one added leaves first
function __process_unlisten_all(event: string): void {
  const list = __process_list(event);
  while (list.length !== 0) __process_unlisten(event, list[list.length - 1].fn);
}
// each listener runs with the object as `this`; a `once` one leaves,
// announced as any removal is, just before it runs
function __process_emit(event: string, args: any[]): boolean {
  const list = __process_list(event);
  if (list.length === 0) {
    if (event === "error") __process_unhandled_error(args.length === 0 ? undefined : args[0]);
    return false;
  }
  for (const l of list.slice()) {
    if (l.once) {
      const at = list.indexOf(l);
      if (at >= 0) __process_unlisten_at(event, list, at);
    }
    l.fn.apply(__process_value, args);
  }
  return true;
}
function __process_unhandled_error(er: any): void {
  if (er instanceof Error) throw er;
  throw new __ProcessUnhandledError(er);
}
// how Node's `inspect` shows a value on one line, nested past depth 2
// as `[Object]` / `[Array]`; only an emit of a non-Error `error` that
// nobody listens to asks
function __process_inspect(v: any, depth: number): string {
  if (typeof v === "string") {
    let q = "'";
    if (v.includes("'")) {
      if (!v.includes('"')) q = '"';
      else if (!v.includes("`") && !v.includes("${")) q = "`";
    }
    let out = q;
    for (const ch of v) {
      if (ch === q || ch === "\\") out += "\\" + ch;
      else if (ch === "\n") out += "\\n";
      else if (ch === "\t") out += "\\t";
      else if (ch === "\r") out += "\\r";
      else out += ch;
    }
    return out + q;
  }
  if (typeof v === "number") return Object.is(v, -0) ? "-0" : String(v);
  if (typeof v === "bigint") return String(v) + "n";
  if (typeof v === "symbol") return v.toString();
  if (typeof v === "function") {
    const name: string = v.name;
    return name.length > 0 ? "[Function: " + name + "]" : "[Function (anonymous)]";
  }
  if (v === null || typeof v !== "object") return String(v);
  if (Array.isArray(v)) {
    if (v.length === 0) return "[]";
    if (depth > 2) return "[Array]";
    const parts: string[] = [];
    for (const x of v) parts.push(__process_inspect(x, depth + 1));
    return "[ " + parts.join(", ") + " ]";
  }
  const keys = Object.keys(v);
  if (keys.length === 0) return "{}";
  if (depth > 2) return "[Object]";
  const parts: string[] = [];
  for (const k of keys) parts.push(k + ": " + __process_inspect(v[k], depth + 1));
  return "{ " + parts.join(", ") + " }";
}
// Node's `validateInteger(code, "code")`: a string that reads as a
// number is that number, and the integer is kept as a 32-bit one
function __process_code_of(code: any): number | undefined {
  if (code === null || code === undefined) return undefined;
  let n: any = code;
  if (typeof code === "string" && code !== "" && !Number.isNaN(Number(code))) n = Number(code);
  if (typeof n !== "number") {
    throw new __ProcessTypeError(
      "ERR_INVALID_ARG_TYPE",
      "The \"code\" argument must be of type number." + __process_received(n),
    );
  }
  const head = "The value of \"code\" is out of range. It must be ";
  if (!Number.isInteger(n)) throw new __ProcessRangeError(head + "an integer. Received " + __process_number(n));
  if (n < -9007199254740991 || n > 9007199254740991) {
    throw new __ProcessRangeError(
      head + ">= -9007199254740991 && <= 9007199254740991. Received " + __process_number(n),
    );
  }
  return n | 0;
}
// how Node's argument errors show the value they got
function __process_received(v: any): string {
  if (v === null || v === undefined) return " Received " + String(v);
  if (typeof v === "function") return " Received function " + v.name;
  if (typeof v === "object") {
    const ctor: any = v.constructor;
    if (typeof ctor === "function" && ctor.name !== "") return " Received an instance of " + ctor.name;
    return " Received " + Object.prototype.toString.call(v);
  }
  if (typeof v === "string") {
    const s: string = v.length > 28 ? v.slice(0, 25) + "..." : v;
    return " Received type string ('" + s + "')";
  }
  if (typeof v === "bigint") return " Received type bigint (" + String(v) + "n)";
  return " Received type " + typeof v + " (" + String(v) + ")";
}
// an integer past 2 ** 32 shows its digits in groups of three
function __process_number(n: number): string {
  const s = String(n);
  if (!Number.isInteger(n) || Math.abs(n) <= 4294967296) return s;
  const start = s[0] === "-" ? 1 : 0;
  let out = "";
  let i = s.length;
  for (; i >= start + 4; i -= 3) out = "_" + s.slice(i - 3, i) + out;
  return s.slice(0, i) + out;
}
// `exitCode`, or 0 while it is unset
function __process_code(): number {
  const c = __process_exit_code;
  if (c === undefined) return 0;
  return c;
}
// the lowering calls this once the job queue is empty, unless the run
// already failed, and runs the queue again when a listener queued a job.
// Node emits again only once its loop ran out of work again, and a job
// alone keeps no loop alive: with no timer or handle to wait on, that is
// never, so the event is emitted once
function __torajs_process_before_exit(): void {
  if (__process_before_exit_done) return;
  __process_before_exit_done = true;
  if (__process_list("beforeExit").length !== 0) __process_emit("beforeExit", [__process_code()]);
}
function __torajs_process_end(code: number): void {
  if (code !== 0) __process_exit_code = code;
  if (!__process_exiting) {
    __process_exiting = true;
    __process_emit("exit", [__process_code()]);
  }
  __torajs_process.exit(__process_code());
}
// the number of the signal `name`; SIGTERM is 15 on every host
function __process_signal(name: string | number): number {
  const key = String(name);
  const table = __process_signals();
  if (!Object.hasOwn(table, key)) throw new __ProcessTypeError("ERR_UNKNOWN_SIGNAL", "Unknown signal: " + key);
  return table[key];
}
function __process_kill(pid: number, sig: number): boolean {
  if (pid !== (pid | 0)) {
    throw new __ProcessTypeError(
      "ERR_INVALID_ARG_TYPE",
      "The \"pid\" argument must be of type number. Received type number (" + pid + ")",
    );
  }
  const errno = __torajs_procx_number(1, pid, sig);
  if (errno !== 0) throw new __ProcessErrnoError(errno, "kill");
  return true;
}
// signal numbers differ between Darwin and Linux
function __process_signals(): Record<string, number> {
  if (__torajs_process.platform === "darwin") {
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
"#;
