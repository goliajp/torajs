//! The source of the built-in `net` module: `Server`, `Socket`,
//! `createServer`, `connect` / `createConnection`, over the byte-stream
//! kernels of torajs-net-rt (`__torajs_net_stream_*`, with the writes,
//! bound port, data copy and errno names the `http` module also uses).
//! Written in TypeScript over `node:events` and compiled with the
//! program that imports it.
//!
//! A socket is an `EventEmitter`, not a `stream.Duplex`: a program
//! that imports `net` does not compile or link `node:stream`. What it
//! answers to of a Duplex: `write` (false at the high-water mark, then
//! `drain`), `end`, `destroy`, `setEncoding`, `pause` / `resume`, a
//! `pipe` that writes each chunk to its destination, pauses while the
//! destination asks for `drain` and ends it at the end, and the events
//! `connect`, `ready`, `data`, `end`, `finish`, `drain`, `close`,
//! `error`. Data flows once a `data` listener is added, `resume` is
//! called or the socket is piped, as in Node; `end` comes after the
//! last `data`. A socket is not an instance of `stream.Duplex`, so
//! `stream.pipeline`, `for await` over a socket and `Readable` methods
//! beyond those are not there.
//!
//! As Node's default (`allowHalfOpen: false`), a socket ends its own
//! side once the peer ended its. Hosts are IPv4: an address literal,
//! `localhost`, or (for `listen`) none, which binds every IPv4 address
//! and reports `0.0.0.0` where Node binds `::`. Not provided (they
//! throw `ERR_METHOD_NOT_IMPLEMENTED`): name lookup for other hosts,
//! IPv6, `setTimeout`, `ref` / `unref`, IPC paths, and string encodings
//! other than UTF-8 and Latin-1. `setNoDelay` and `setKeepAlive` answer
//! the socket and change nothing.
//!
//! [`super::node_net_socket`] holds `Socket`.

pub(super) const SRC: &str = r#"import { EventEmitter, EventName, Listener } from "node:events";
import { Buffer } from "node:internal/buffer";

class __NetError extends Error {
  code: string;
  constructor(message: string, code: string) {
    super(message);
    this.code = code;
  }
  toString(): string {
    return this.name + " [" + this.code + "]: " + this.message;
  }
}

class __NetRangeError extends RangeError {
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
  return new __NetError("The " + what + " method is not implemented", "ERR_METHOD_NOT_IMPLEMENTED");
}

function __sysError(syscall: string, code: string, errno: number, address: string, port: number): Error {
  if (errno === 2e6) {
    const denied: any = new Error("Requires " + (syscall === "listen" ? "net-listen" : "net-out") + " access, which this program was built without (--deny-net)");
    denied.name = "NotCapable";
    return denied;
  }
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

function __badPort(port: any): Error {
  return new __NetRangeError("options.port should be >= 0 and < 65536. Received " + String(port) + ".", "ERR_SOCKET_BAD_PORT");
}

function __port(port: any): number {
  const p = port === undefined || port === null ? 0 : Number(port);
  if (!(p >= 0 && p < 65536 && p === Math.floor(p))) throw __badPort(port);
  return p;
}

function __hostOf(h: string): string {
  return h === "" ? "0.0.0.0" : h === "localhost" ? "127.0.0.1" : h;
}

export type AddressInfo = { address: string; family: string; port: number };

// one end of the socket `id` as the kernel reports it (`peer` 1: the
// peer's), or null when it has none
function __addressOf(id: number, peer: number): AddressInfo | null {
  if (id < 0) return null;
  const s = __torajs_net_stream_address(id, peer);
  const at = s.lastIndexOf(":");
  if (at < 0) return null;
  return { address: s.substring(0, at), family: "IPv4", port: Number(s.substring(at + 1)) };
}

let __ticks: (() => void)[] = [];
let __draining = false;

function __runTicks(): void {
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

const __GONE = -1;
const __HIGH_WATER = 16384;
const __LATIN1 = 1;

const __servers: Map<number, Server> = new Map();
const __sockets: Map<number, Socket> = new Map();
let __pumping = false;

function __pumpOn(): void {
  if (!__pumping) {
    __pumping = true;
    __pump();
  }
}

async function __pump(): Promise<void> {
  while (__servers.size + __sockets.size > 0) {
    await __torajs_net_stream_wait();
    for (;;) {
      const ev = __torajs_net_stream_next();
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
    const server = __servers.get(Number(ev[2]));
    if (server === undefined) __torajs_net_stream_destroy(id);
    else server.__accept(id);
    return;
  }
  const sock = __sockets.get(id);
  if (sock === undefined) return;
  if (kind === "data") {
    const body = new Buffer(Number(ev[2]));
    __torajs_net_body(body);
    sock.__arrived(body);
  } else if (kind === "connect") {
    sock.__connected();
  } else if (kind === "end") {
    sock.__peerEnded();
  } else if (kind === "drained") {
    sock.__drained(Number(ev[2]));
  } else if (kind === "finish") {
    sock.__finished(Number(ev[2]));
  } else if (kind === "closed") {
    __sockets.delete(id);
    sock.__gone(null);
  } else if (kind === "failed") {
    __sockets.delete(id);
    const syscall = ev.length > 4 ? ev[4] : sock.connecting ? "connect" : "read";
    const addr = sock.connecting ? sock.__connHost : "";
    sock.__gone(__sysError(syscall, ev[2], Number(ev[3]), addr, sock.__connPort));
  }
}

// the bytes of `s` in UTF-8
function __utf8Length(s: string): number {
  let n = 0;
  for (let i = 0; i < s.length; i++) {
    const c = s.charCodeAt(i);
    if (c < 0x80) n += 1;
    else if (c < 0x800) n += 2;
    else if (c >= 0xd800 && c < 0xdc00 && i + 1 < s.length && (s.charCodeAt(i + 1) & 0xfc00) === 0xdc00) {
      n += 4;
      i++;
    } else n += 3;
  }
  return n;
}

// the trailing bytes of `b` that begin a UTF-8 sequence not yet whole
function __utf8Tail(b: Uint8Array): number {
  const n = b.length;
  for (let k = 1; k <= 3 && k <= n; k++) {
    const c = b[n - k];
    if ((c & 0xc0) === 0x80) continue;
    const need = c >= 0xf0 ? 4 : c >= 0xe0 ? 3 : c >= 0xc0 ? 2 : 1;
    return need > k ? k : 0;
  }
  return 0;
}
"#;

/// `Server`, the factories and the module object.
pub(super) const SERVER_SRC: &str = r#"
export class Server extends EventEmitter {
  listening: boolean = false;
  __id: number = -1;
  __conns: number = 0;
  __closing: boolean = false;
  __allowHalfOpen: boolean = false;

  // `options` is an options object or the connection listener
  constructor(options?: any, listener?: any) {
    super();
    if (typeof options === "object" && options !== null && options.allowHalfOpen === true) this.__allowHalfOpen = true;
    const l = typeof options === "function" ? options : listener;
    if (typeof l === "function") this.on("connection", l);
  }

  listen(...args: any[]): this {
    let port: any = undefined;
    let host: any = undefined;
    let backlog = 511;
    let cb: any = undefined;
    let i = 0;
    if (args.length > 0 && typeof args[0] === "object" && args[0] !== null) {
      port = args[0].port;
      host = args[0].host;
      if (args[0].backlog !== undefined) backlog = Number(args[0].backlog);
      i = 1;
    } else {
      if (i < args.length && typeof args[i] !== "function") port = args[i++];
      if (i < args.length && typeof args[i] === "string") host = args[i++];
      if (i < args.length && typeof args[i] === "number") backlog = args[i++];
    }
    if (i < args.length && typeof args[i] === "function") cb = args[i];
    if (typeof port === "string" && port !== "" && String(Number(port)) !== port) throw __notImplemented("listen() on an IPC path");
    const p = __port(port);
    const h: string = host === undefined || host === null ? "" : String(host);
    if (cb !== undefined) this.once("listening", cb);
    const id = __torajs_net_stream_listen(h, p, backlog);
    if (id === -1e6) throw __notImplemented("listen() on a host name (" + h + ")");
    if (id < 0) {
      const e = __sysError("listen", __torajs_net_code(-id), -id, __hostOf(h), p);
      __tick(() => {
        this.emit("error", e);
      });
      return this;
    }
    this.__id = id;
    this.__closing = false;
    this.listening = true;
    __servers.set(id, this);
    __pumpOn();
    __tick(() => {
      this.emit("listening");
    });
    return this;
  }

  address(): AddressInfo | null {
    if (!this.listening) return null;
    return __addressOf(this.__id, 0);
  }

  close(cb?: (err?: Error) => void): this {
    if (typeof cb === "function") {
      if (!this.listening) {
        __tick(() => {
          cb(new __NetError("Server is not running.", "ERR_SERVER_NOT_RUNNING"));
        });
      } else {
        this.once("close", cb as Listener);
      }
    }
    if (!this.listening) return this;
    this.listening = false;
    this.__closing = true;
    if (__servers.delete(this.__id)) __torajs_net_close(this.__id);
    this.__maybeClosed();
    return this;
  }

  getConnections(cb: (err: Error | null, count: number) => void): this {
    const n = this.__conns;
    __tick(() => {
      cb(null, n);
    });
    return this;
  }

  ref(): this {
    throw __notImplemented("ref()");
  }

  unref(): this {
    throw __notImplemented("unref()");
  }

  __accept(id: number): void {
    const sock = new Socket();
    sock.allowHalfOpen = this.__allowHalfOpen;
    sock.__adopt(id, this);
    this.__conns++;
    this.emit("connection", sock);
  }

  __connGone(): void {
    this.__conns--;
    this.__maybeClosed();
  }

  __maybeClosed(): void {
    if (this.__closing && !this.listening && this.__conns === 0) {
      this.__closing = false;
      __tick(() => {
        this.emit("close");
      });
    }
  }
}

export function createServer(options?: any, listener?: any): Server {
  return new Server(options, listener);
}

export function connect(...args: any[]): Socket {
  const sock = new Socket(typeof args[0] === "object" ? args[0] : undefined);
  return sock.connect(...args);
}

export function createConnection(...args: any[]): Socket {
  return connect(...args);
}

const __net = { Server, Socket, connect, createConnection, createServer };

export default __net;
"#;
