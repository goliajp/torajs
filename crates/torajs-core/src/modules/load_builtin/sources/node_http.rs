//! The source of the built-in `http` module, part one: the event loop
//! over the socket kernels, the coded errors and `IncomingMessage`
//! ([`super::node_http_tables`] holds the two tables). Written in
//! TypeScript over `node:events` and `node:stream` and compiled with
//! the program that imports it;
//! [`super::node_http_outgoing`] holds `OutgoingMessage` and the header
//! checks, [`super::node_http_server`] `Server` and `ServerResponse`,
//! [`super::node_http_client`] `ClientRequest`, `request`, `get` and
//! `Agent`.
//!
//! The sockets and the HTTP/1.1 framing are runtime kernels
//! (torajs-net-rt over torajs-http1): a request reaches the server
//! whole, its body included, and a response reaches the client whole.
//! The loop waits on the kernels' promise while the module holds a
//! socket, so a program ends once its servers are closed and its
//! requests answered. A body is pushed to its `IncomingMessage` as one
//! `Buffer` (`internal/buffer`), copied once out of the kernels; a
//! `Buffer` or `Uint8Array` written goes to them as it is.
//!
//! The sockets the module holds are in three maps by kind, each typed,
//! so no event goes through dynamic dispatch.
//!
//! Hosts are IPv4: an address literal, `localhost`, or (for `listen`)
//! none, which binds every IPv4 address and reports `0.0.0.0` where
//! Node binds `::`. A client request uses one connection and closes it
//! after the response; a server keeps a connection open between
//! requests unless either side asks to close it, and `close()` ends
//! the idle ones, those that never sent a request included.
//!
//! Not provided (they throw `ERR_METHOD_NOT_IMPLEMENTED`): requests
//! through an `Agent` other than `globalAgent`, name lookup for a host
//! that is no IPv4 literal, IPv6, `https:` URLs, timeouts (`setTimeout`
//! on a server, request, response or socket), `writeContinue`,
//! `writeProcessing`, `ref` / `unref` on a server, `upgrade` /
//! `connect` handling, trailers (`addTrailers`),
//! `rawHeaders` on a request sent, and body encodings other than UTF-8
//! and Latin-1. The socket a `connection` listener gets is a stand-in
//! with `destroy` and the no-op `setNoDelay` / `setKeepAlive`. A client
//! that is sent a malformed response gets `Parse Error` with code
//! `HPE_INVALID`, where Node names the parser state that failed.

pub(super) const SRC: &str = r#"import { EventEmitter } from "node:events";
import { Readable } from "node:stream";
import { Buffer } from "node:internal/buffer";

class __HttpError extends Error {
  code: string;
  constructor(message: string, code: string) {
    super(message);
    this.code = code;
  }
  toString(): string {
    return this.name + " [" + this.code + "]: " + this.message;
  }
}

class __HttpTypeError extends TypeError {
  code: string;
  constructor(message: string, code: string) {
    super(message);
    this.code = code;
  }
  toString(): string {
    return this.name + " [" + this.code + "]: " + this.message;
  }
}

class __HttpRangeError extends RangeError {
  code: string;
  constructor(message: string, code: string) {
    super(message);
    this.code = code;
  }
  toString(): string {
    return this.name + " [" + this.code + "]: " + this.message;
  }
}

function __notImplemented(what: string): Error {
  return new __HttpError("The " + what + " method is not implemented", "ERR_METHOD_NOT_IMPLEMENTED");
}

// the socket errors Node reports, from the kernels' code and errno
function __sysError(syscall: string, code: string, errno: number, address: string, port: number): Error {
  // a build without the capability (`--deny-net`) put a refusal in
  // place of the listen or connect kernel; its answer is Deno's error
  if (errno === 2e6) return __notCapable(syscall === "listen" ? "net-listen" : "net-out");
  const where = address === "" ? "" : " " + address + ":" + port;
  const e: any = new Error(syscall + " " + code + where);
  e.errno = -errno;
  e.code = code;
  e.syscall = syscall;
  if (address !== "") {
    e.address = address;
    e.port = port;
  }
  return e;
}

// worded as fetch's refusal is
function __notCapable(capability: string): Error {
  const e: any = new Error("Requires " + capability + " access, which this program was built without (--deny-net)");
  e.name = "NotCapable";
  return e;
}

function __hangUp(): Error {
  const e: any = new Error("socket hang up");
  e.code = "ECONNRESET";
  return e;
}

let __ticks: (() => void)[] = [];
let __draining = false;

function __runTicks(): void {
  // callbacks queued while running run in this same drain
  for (let i = 0; i < __ticks.length; i++) __ticks[i]();
  __ticks = [];
  __draining = false;
}

function __tick(fn: () => void): void {
  __ticks.push(fn);
  if (!__draining) {
    __draining = true;
    queueMicrotask(__runTicks);
  }
}

// what a write's answer means: the handle is gone, or HTTP cannot
// carry the head; any other answer is the output not yet written,
// which at or past the high-water mark waits for 'drain'
const __GONE = -1;
const __REFUSED = -2;
const __HIGH_WATER = 16384;

// the sockets the module holds, by what answers for them
const __listeners: Map<number, Server> = new Map();
const __accepted: Map<number, __Conn> = new Map();
const __opened: Map<number, ClientRequest> = new Map();
let __pumping = false;

function __held(): number {
  return __listeners.size + __accepted.size + __opened.size;
}

// a socket was added to one of the maps
function __pumpOn(): void {
  if (!__pumping) {
    __pumping = true;
    __pump();
  }
}

async function __pump(): Promise<void> {
  while (__held() > 0) {
    await __torajs_net_wait();
    for (;;) {
      const ev = __torajs_net_next();
      if (ev.length === 0) break;
      __dispatch(ev);
    }
  }
  __pumping = false;
}

function __dispatch(ev: string[]): void {
  const kind = ev[0];
  const id = Number(ev[1]);
  if (kind === "accepted") {
    const server = __listeners.get(Number(ev[2]));
    if (server === undefined) __torajs_net_close(id);
    else server.__accept(id);
    return;
  }
  if (kind === "request") {
    const conn = __accepted.get(id);
    if (conn !== undefined) conn.server.__request(conn, ev);
    return;
  }
  if (kind === "drained") {
    const conn = __accepted.get(id);
    if (conn !== undefined) conn.__drained();
    const req = __opened.get(id);
    if (req !== undefined) req.__drained();
    return;
  }
  if (kind === "closed") {
    const conn = __accepted.get(id);
    if (conn !== undefined) {
      __accepted.delete(id);
      conn.__gone();
    }
    return;
  }
  const req = __opened.get(id);
  if (req === undefined) return;
  __opened.delete(id);
  if (kind === "response") req.__response(ev);
  else req.__failed(ev[2], Number(ev[3]));
}

// the headers Node keeps the first of when a message repeats them
const __SINGLE = [
  "age", "authorization", "content-length", "content-type", "etag", "expires", "from",
  "host", "if-modified-since", "if-unmodified-since", "last-modified", "location",
  "max-forwards", "proxy-authorization", "referer", "retry-after", "server", "user-agent",
];

// the socket a 'connection' listener gets: what of net.Socket an
// accepted connection answers to
class __Socket extends EventEmitter {
  destroyed: boolean = false;
  __conn: __Conn | null = null;

  constructor() {
    super();
  }

  destroy(err?: any): this {
    const conn = this.__conn;
    if (conn !== null) conn.__drop();
    return this;
  }

  setNoDelay(noDelay?: boolean): this {
    return this;
  }

  setKeepAlive(enable?: boolean, delay?: number): this {
    return this;
  }

  setTimeout(ms: number, cb?: any): this {
    throw __notImplemented("setTimeout()");
  }
}

export class IncomingMessage extends Readable {
  httpVersion: string = "1.1";
  httpVersionMajor: number = 1;
  httpVersionMinor: number = 1;
  method: string | undefined = undefined;
  url: string | undefined = undefined;
  statusCode: number | undefined = undefined;
  statusMessage: string | undefined = undefined;
  rawHeaders: string[] = [];
  trailers: Record<string, any> = {};
  rawTrailers: string[] = [];
  complete: boolean = false;
  aborted: boolean = false;
  socket: __Socket | null = null;
  __keepAlive: boolean = false;
  // `headers` and `headersDistinct` as Node keeps them: built from
  // rawHeaders on the first read, replaced by an assignment
  __headers: Record<string, any> | null = null;
  __headersDistinct: Record<string, string[]> | null = null;

  constructor() {
    super();
  }

  _read(size: number): void {}

  get headers(): Record<string, any> {
    const got = this.__headers;
    if (got !== null) return got;
    // merged in a Map: a header may be named after an Object.prototype
    // member, which a plain object would report as already present
    const acc = new Map<string, any>();
    const raw = this.rawHeaders;
    for (let i = 0; i + 1 < raw.length; i += 2) {
      const key = raw[i].toLowerCase();
      const value = raw[i + 1];
      const had = acc.get(key);
      if (had === undefined) {
        if (key === "set-cookie") acc.set(key, [value]);
        else acc.set(key, value);
      } else if (key === "set-cookie") {
        had.push(value);
      } else if (key === "cookie") {
        acc.set(key, had + "; " + value);
      } else if (__SINGLE.indexOf(key) < 0) {
        acc.set(key, had + ", " + value);
      }
    }
    // defined, not assigned, so a name like `__proto__` never reaches a
    // setter; Node drops `__proto__` from this object
    const dst: Record<string, any> = {};
    for (const [k, v] of acc) {
      if (k === "__proto__") continue;
      Object.defineProperty(dst, k, { value: v, writable: true, enumerable: true, configurable: true });
    }
    this.__headers = dst;
    return dst;
  }

  set headers(value: Record<string, any>) {
    this.__headers = value;
  }

  get headersDistinct(): Record<string, string[]> {
    const got = this.__headersDistinct;
    if (got !== null) return got;
    const acc = new Map<string, string[]>();
    const raw = this.rawHeaders;
    for (let i = 0; i + 1 < raw.length; i += 2) {
      const key = raw[i].toLowerCase();
      const seen = acc.get(key);
      if (seen === undefined) acc.set(key, [raw[i + 1]]);
      else seen.push(raw[i + 1]);
    }
    // a null-prototype object as in Node, where `__proto__` is an own key
    const dst: Record<string, string[]> = Object.create(null);
    for (const [k, v] of acc) {
      Object.defineProperty(dst, k, { value: v, writable: true, enumerable: true, configurable: true });
    }
    this.__headersDistinct = dst;
    return dst;
  }

  set headersDistinct(value: Record<string, string[]>) {
    this.__headersDistinct = value;
  }

  // a message event's fields from `at` on: version, keep-alive, body
  // length, then the name and value pairs, kept raw; the body is the
  // kernels' until the next event is taken
  __fill(ev: string[], at: number): void {
    this.httpVersion = ev[at];
    this.httpVersionMinor = ev[at] === "1.0" ? 0 : 1;
    this.__keepAlive = ev[at + 1] === "1";
    for (let i = at + 3; i + 1 < ev.length; i += 2) {
      this.rawHeaders.push(ev[i]);
      this.rawHeaders.push(ev[i + 1]);
    }
    const n = Number(ev[at + 2]);
    if (n > 0) {
      const body = new Buffer(n);
      __torajs_net_body(body);
      this.push(body);
    }
    this.complete = true;
    this.push(null);
  }

  setTimeout(ms: number, cb?: any): this {
    throw __notImplemented("setTimeout()");
  }
}

// the server fills a request through a function, not the method:
// called from a Server method, the method's event reads as `any`
function __fillMessage(msg: IncomingMessage, ev: string[], at: number): void {
  msg.__fill(ev, at);
}

"#;
