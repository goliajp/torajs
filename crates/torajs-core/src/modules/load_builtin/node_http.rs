//! The source of the built-in `http` module, part one: the event loop
//! over the socket kernels, the coded errors, `IncomingMessage` and the
//! two tables. Written in TypeScript over `node:events` and
//! `node:stream` and compiled with the program that imports it;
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
  headers: Record<string, any> = {};
  headersDistinct: Record<string, string[]> = {};
  rawHeaders: string[] = [];
  trailers: Record<string, any> = {};
  rawTrailers: string[] = [];
  complete: boolean = false;
  aborted: boolean = false;
  socket: __Socket | null = null;
  __keepAlive: boolean = false;

  constructor() {
    super();
  }

  _read(size: number): void {}

  // a message event's fields from `at` on: version, keep-alive, body
  // length, then the name and value pairs; the body is the kernels'
  // until the next event is taken
  __fill(ev: string[], at: number): void {
    this.httpVersion = ev[at];
    this.httpVersionMinor = ev[at] === "1.0" ? 0 : 1;
    this.__keepAlive = ev[at + 1] === "1";
    for (let i = at + 3; i + 1 < ev.length; i += 2) {
      const name = ev[i];
      const value = ev[i + 1];
      this.rawHeaders.push(name);
      this.rawHeaders.push(value);
      const key = name.toLowerCase();
      const seen = this.headersDistinct[key];
      if (seen === undefined) this.headersDistinct[key] = [value];
      else seen.push(value);
      const had = this.headers[key];
      if (had === undefined) {
        if (key === "set-cookie") this.headers[key] = [value];
        else this.headers[key] = value;
      } else if (key === "set-cookie") {
        had.push(value);
      } else if (key === "cookie") {
        this.headers[key] = had + "; " + value;
      } else if (__SINGLE.indexOf(key) < 0) {
        this.headers[key] = had + ", " + value;
      }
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

export const METHODS: string[] = [
  "ACL", "BIND", "CHECKOUT", "CONNECT", "COPY", "DELETE", "GET", "HEAD", "LINK", "LOCK",
  "M-SEARCH", "MERGE", "MKACTIVITY", "MKCALENDAR", "MKCOL", "MOVE", "NOTIFY", "OPTIONS",
  "PATCH", "POST", "PROPFIND", "PROPPATCH", "PURGE", "PUT", "QUERY", "REBIND", "REPORT",
  "SEARCH", "SOURCE", "SUBSCRIBE", "TRACE", "UNBIND", "UNLINK", "UNLOCK", "UNSUBSCRIBE",
];

export const STATUS_CODES: Record<string, string> = {
  "100": "Continue", "101": "Switching Protocols", "102": "Processing", "103": "Early Hints",
  "200": "OK", "201": "Created", "202": "Accepted", "203": "Non-Authoritative Information",
  "204": "No Content", "205": "Reset Content", "206": "Partial Content", "207": "Multi-Status",
  "208": "Already Reported", "226": "IM Used", "300": "Multiple Choices",
  "301": "Moved Permanently", "302": "Found", "303": "See Other", "304": "Not Modified",
  "305": "Use Proxy", "307": "Temporary Redirect", "308": "Permanent Redirect",
  "400": "Bad Request", "401": "Unauthorized", "402": "Payment Required", "403": "Forbidden",
  "404": "Not Found", "405": "Method Not Allowed", "406": "Not Acceptable",
  "407": "Proxy Authentication Required", "408": "Request Timeout", "409": "Conflict",
  "410": "Gone", "411": "Length Required", "412": "Precondition Failed",
  "413": "Payload Too Large", "414": "URI Too Long", "415": "Unsupported Media Type",
  "416": "Range Not Satisfiable", "417": "Expectation Failed", "418": "I'm a Teapot",
  "421": "Misdirected Request", "422": "Unprocessable Entity", "423": "Locked",
  "424": "Failed Dependency", "425": "Too Early", "426": "Upgrade Required",
  "428": "Precondition Required", "429": "Too Many Requests",
  "431": "Request Header Fields Too Large", "451": "Unavailable For Legal Reasons",
  "500": "Internal Server Error", "501": "Not Implemented", "502": "Bad Gateway",
  "503": "Service Unavailable", "504": "Gateway Timeout", "505": "HTTP Version Not Supported",
  "506": "Variant Also Negotiates", "507": "Insufficient Storage", "508": "Loop Detected",
  "509": "Bandwidth Limit Exceeded", "510": "Not Extended",
  "511": "Network Authentication Required",
};

export const maxHeaderSize: number = 16384;

// there is no pool of parsers to size; the argument is checked as Node does
export function setMaxIdleHTTPParsers(max: number): void {
  if (typeof max !== "number") {
    throw new __HttpTypeError('The "max" argument must be of type number. Received ' + typeof max, "ERR_INVALID_ARG_TYPE");
  }
  if (!Number.isInteger(max) || max < 1) {
    throw new __HttpRangeError('The value of "max" is out of range. It must be >= 1 && <= 9007199254740991. Received ' + String(max), "ERR_OUT_OF_RANGE");
  }
}
"#;
