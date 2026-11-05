//! The source of the built-in `child_process` module on a POSIX host:
//! the synchronous `spawnSync`, `execFileSync` and `execSync`, written
//! in TypeScript over two runtime kernels and compiled with the
//! program that imports it. The default export is the module object.
//!
//! Options read: `cwd`, `env`, `input` (a string or bytes), `encoding`
//! and `stdio` as one of `"pipe"`, `"inherit"` or `"ignore"`. Output
//! without an encoding is a `Buffer`: a `Uint8Array` whose
//! `toString(encoding)` decodes it, the part of Node's `Buffer` this
//! module hands out. Errors are shaped as bun reports them: a program
//! not found along `PATH` is `Executable not found in $PATH`, any other
//! failure to start one names `posix_spawn`.
//!
//! Not provided: the asynchronous `spawn`, `exec`, `execFile` and
//! `fork`, the `timeout`, `killSignal`, `maxBuffer`, `shell`, `uid`,
//! `gid`, `argv0` and `detached` options, and `stdio` as an array.
//!
//! The exported calls are typed; the argument list's position stays
//! `any` inside the implementations only, because the options may take
//! its place and the checker does not yet admit an object literal to a
//! union of an array and a struct with optional fields.

pub(super) const SRC: &str = r#"export type SpawnSyncOptions = {
  cwd?: string;
  input?: string | Uint8Array;
  env?: Record<string, string | undefined>;
  encoding?: string;
  stdio?: string;
};

// a stream not piped reads `null`; a run that never started has no
// output at all
export type SpawnSyncReturns = {
  pid: number;
  status: number | null;
  signal: string | null;
  output: (string | Buffer | null)[] | null;
  stdout: string | Buffer | null | undefined;
  stderr: string | Buffer | null | undefined;
  error?: Error;
};

// the part of Node's `Buffer` this module hands out
class Buffer extends Uint8Array {
  toString(encoding?: string): string {
    return __decode(__latin1(this), encoding === undefined ? "utf8" : encoding);
  }
}

// the bytes as a string of as many code units
function __latin1(bytes: Uint8Array): string {
  const parts: string[] = [];
  for (let i = 0; i < bytes.length; i++) parts.push(String.fromCharCode(bytes[i]));
  return parts.join("");
}

function __buffer(raw: string): Buffer {
  const out = new Buffer(raw.length);
  for (let i = 0; i < raw.length; i++) out[i] = raw.charCodeAt(i);
  return out;
}

const __HEX = "0123456789abcdef";
const __BASE64 = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

// the bytes `raw` spells, decoded as Node's `buf.toString(encoding)`
function __decode(raw: string, encoding: string): string {
  const enc = encoding.toLowerCase();
  if (enc === "utf8" || enc === "utf-8") return __torajs_cp_utf8(raw);
  if (enc === "latin1" || enc === "binary") return raw;
  const parts: string[] = [];
  if (enc === "ascii") {
    for (let i = 0; i < raw.length; i++) parts.push(String.fromCharCode(raw.charCodeAt(i) & 0x7f));
  } else if (enc === "hex") {
    for (let i = 0; i < raw.length; i++) {
      const b = raw.charCodeAt(i);
      parts.push(__HEX[b >> 4] + __HEX[b & 15]);
    }
  } else if (enc === "ucs2" || enc === "ucs-2" || enc === "utf16le" || enc === "utf-16le") {
    for (let i = 0; i + 1 < raw.length; i += 2) {
      parts.push(String.fromCharCode(raw.charCodeAt(i) | (raw.charCodeAt(i + 1) << 8)));
    }
  } else if (enc === "base64" || enc === "base64url") {
    const url = enc === "base64url";
    const table = url ? __BASE64.slice(0, 62) + "-_" : __BASE64;
    for (let i = 0; i < raw.length; i += 3) {
      const n = raw.length - i;
      const b0 = raw.charCodeAt(i);
      const b1 = n > 1 ? raw.charCodeAt(i + 1) : 0;
      const b2 = n > 2 ? raw.charCodeAt(i + 2) : 0;
      parts.push(table[b0 >> 2] + table[((b0 & 3) << 4) | (b1 >> 4)]);
      parts.push(n > 1 ? table[((b1 & 15) << 2) | (b2 >> 6)] : url ? "" : "=");
      parts.push(n > 2 ? table[b2 & 63] : url ? "" : "=");
    }
  } else {
    throw new TypeError("Unknown encoding: " + encoding);
  }
  return parts.join("");
}

// the `flags` bits the run kernel reads; a stream neither piped nor
// ignored is inherited
const __PIPE = [1, 2, 4];
const __LATIN1_OUT = 8;
const __IGNORE = [16, 32, 64];
const __LATIN1_IN = 128;

// every item ended by a NUL, which no argument or variable can hold
function __pack(items: string[], what: string): string {
  const parts: string[] = [];
  for (const item of items) {
    if (item.indexOf("\0") >= 0) {
      throw new TypeError("The argument '" + what + "' must be a string without null bytes");
    }
    parts.push(item);
    parts.push("\0");
  }
  return parts.join("");
}

// how one run ended, in Node's spelling
class __Run {
  pid: number = 0;
  status: number | null = null;
  signal: string | null = null;
  out: string | Buffer | null = null;
  err: string | Buffer | null = null;
  error: Error | undefined = undefined;
}

// the error for a program that never started, keyed in bun's order
function __spawnError(file: string, args: string[], code: string, errno: number, text: string, path: string): Error {
  const e: any = path === ""
    ? new Error("Executable not found in $PATH: \"" + file + "\"")
    : new Error(code + ": " + text + ", posix_spawn '" + path + "'");
  e.code = code;
  e.path = file;
  if (path === "") {
    e.errno = -errno;
    e.syscall = "spawnSync " + file;
  } else {
    e.syscall = "spawnSync " + file;
    e.errno = -errno;
  }
  e.spawnargs = args;
  return e;
}

// the options arrive in the `any` lane: an object literal in the place
// of the argument list cannot be typed as `SpawnSyncOptions` there
function __run(file: string, args: string[], options: any): __Run {
  const opts: any = options === undefined ? {} : options;
  const encoding: string =
    opts.encoding === undefined || opts.encoding === "buffer" ? "" : String(opts.encoding);
  const stdio: string = opts.stdio === undefined ? "pipe" : String(opts.stdio);
  let flags = 0;
  for (let i = 0; i < 3; i++) {
    if (stdio === "pipe") flags |= __PIPE[i];
    else if (stdio === "ignore") flags |= __IGNORE[i];
    else if (stdio !== "inherit") throw new TypeError("not yet supported: stdio '" + stdio + "'");
  }
  const utf8 = encoding.toLowerCase() === "utf8" || encoding.toLowerCase() === "utf-8";
  if (!utf8) flags |= __LATIN1_OUT;
  let input = "";
  const given = opts.input;
  if (typeof given === "string") {
    input = String(given);
  } else if (given !== undefined) {
    input = __latin1(given);
    flags |= __LATIN1_IN;
  }
  const source = opts.env === undefined ? process.env : opts.env;
  const env: string[] = [];
  for (const name of Object.keys(source)) {
    const value = source[name];
    if (value !== undefined) env.push(name + "=" + value);
  }
  const cwd: string = opts.cwd === undefined ? "" : String(opts.cwd);
  if (cwd.indexOf("\0") >= 0) {
    throw new TypeError("The argument 'options.cwd' must be a string without null bytes");
  }
  // a name is searched along the child's `PATH`, else the program's
  const childPath = source.PATH;
  const search = childPath !== undefined ? String(childPath) : process.env.PATH;
  const argv = __pack([search === undefined ? "" : search, file].concat(args), "args");
  const got = __torajs_cp_run(argv, __pack(env, "options.env"), cwd, input, flags);
  const run = new __Run();
  if (got[3] !== "") {
    run.error = __spawnError(file, args, got[4], Number(got[3]), got[5], got[6]);
    return run;
  }
  run.pid = Number(got[0]);
  run.status = got[1] === "" ? null : Number(got[1]);
  // a signal without a name (Linux's real-time ones) reads "", as in Node
  run.signal = got[1] === "" ? got[2] : null;
  if (flags & __PIPE[1]) run.out = __output(got[7], encoding, utf8);
  if (flags & __PIPE[2]) run.err = __output(got[8], encoding, utf8);
  return run;
}

function __output(text: string, encoding: string, utf8: boolean): string | Buffer {
  if (utf8) return text;
  if (encoding === "") return __buffer(text);
  return __decode(text, encoding);
}

function __text(value: string | Buffer): string {
  return typeof value === "string" ? value : value.toString();
}

// the argument list may be left out with the options in its place
function __args(args: any): string[] {
  return Array.isArray(args) ? args : [];
}

function __options(args: any, options: SpawnSyncOptions | undefined): any {
  return args === undefined || Array.isArray(args) ? options : args;
}

export function spawnSync(file: string, options?: SpawnSyncOptions): SpawnSyncReturns;
export function spawnSync(
  file: string,
  args?: string[],
  options?: SpawnSyncOptions,
): SpawnSyncReturns;
export function spawnSync(
  file: string,
  args?: any,
  options?: SpawnSyncOptions,
): SpawnSyncReturns {
  const run = __run(file, __args(args), __options(args, options));
  if (run.error !== undefined) {
    return {
      signal: null,
      status: null,
      output: null,
      pid: 0,
      error: run.error,
      stdout: undefined,
      stderr: undefined,
    };
  }
  return {
    signal: run.signal,
    status: run.status,
    output: [null, run.out, run.err],
    pid: run.pid,
    stdout: run.out,
    stderr: run.err,
  };
}

// the run's result, or its failure thrown with the result attached
function __checked(run: __Run, command: string, options: any): string | Buffer | null {
  if (run.error !== undefined) {
    const e: any = run.error;
    e.signal = null;
    e.status = null;
    e.output = null;
    e.pid = 0;
    e.stdout = undefined;
    e.stderr = undefined;
    throw e;
  }
  // stderr goes to the parent's own unless the caller placed it
  if ((options === undefined || options.stdio === undefined) && run.err !== null) {
    const text = __text(run.err);
    if (text.length > 0) process.stderr.write(text);
  }
  if (run.status !== 0) {
    let message = "Command failed: " + command;
    if (run.err !== null) {
      const text = __text(run.err);
      if (text.length > 0) message += "\n" + text;
    }
    const e: any = new Error(message);
    e.signal = run.signal;
    e.status = run.status;
    e.output = [null, run.out, run.err];
    e.pid = run.pid;
    e.stdout = run.out;
    e.stderr = run.err;
    throw e;
  }
  return run.out;
}

export function execFileSync(file: string, options?: SpawnSyncOptions): string | Buffer | null;
export function execFileSync(
  file: string,
  args?: string[],
  options?: SpawnSyncOptions,
): string | Buffer | null;
export function execFileSync(
  file: string,
  args?: any,
  options?: SpawnSyncOptions,
): string | Buffer | null {
  const list = __args(args);
  const opts = __options(args, options);
  const command = [file].concat(list).join(" ");
  return __checked(__run(file, list, opts), command, opts);
}

export function execSync(command: string, options?: SpawnSyncOptions): string | Buffer | null {
  return __checked(__run("/bin/sh", ["-c", command], options), command, options);
}

const __child_process = {
  execFileSync,
  execSync,
  spawnSync,
};

export default __child_process;
"#;
