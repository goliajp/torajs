//! The source of the built-in `http` module, part three: `Server`,
//! `ServerResponse` and `createServer`. A connection is the server's
//! from the moment it is accepted (its `connection` event comes before
//! any `request` on it), and its requests are answered in the order they
//! arrived: the next one reaches the `request` listeners once the
//! response before it has ended.
//!
//! A response's framing follows Node's: none for a response to `HEAD`
//! or with status 1xx, 204 or 304, else a `Content-Length` the program
//! set, else the length of the body when `end` brings all of it before
//! any head was written, else chunked on HTTP/1.1 and the connection's
//! end on HTTP/1.0. `Date`, `Connection` and (when the connection stays
//! open) `Keep-Alive: timeout=5` are added, once the framing has decided
//! whether it can stay open, unless the program set them.
//!
//! A request emits `close` after its response does. A peer that hangs
//! up before its response has ended takes the response with it: the
//! response emits `close`, and what is written to it after is dropped.

pub(super) const SRC: &str = r#"
// one accepted connection and the requests waiting on it
class __Conn {
  id: number;
  server: Server;
  socket: __Socket;
  busy: boolean = false;
  cur: ServerResponse | null = null;
  waiting: ServerResponse[] = [];
  constructor(id: number, server: Server, socket: __Socket) {
    this.id = id;
    this.server = server;
    this.socket = socket;
  }

  __drained(): void {
    const res = this.cur;
    if (res !== null) res.__drained();
  }

  // the peer hung up: the socket is gone already
  __gone(): void {
    const res = this.cur;
    this.cur = null;
    this.busy = false;
    this.waiting = [];
    this.socket.destroyed = true;
    if (res !== null) res.__drop();
    this.server.__connGone(this);
  }

  // the program ends the connection
  __drop(): void {
    if (!__accepted.delete(this.id)) return;
    __torajs_net_close(this.id);
    this.__gone();
  }
}

export class ServerResponse extends OutgoingMessage {
  statusCode: number = 200;
  statusMessage: string | undefined = undefined;
  sendDate: boolean = true;
  req: IncomingMessage;
  socket: __Socket | null;
  __conn: __Conn;
  __keep: boolean = false;
  __closed: boolean = false;

  constructor(req: IncomingMessage, conn: __Conn) {
    super();
    this.req = req;
    this.__conn = conn;
    this.__id = conn.id;
    this.socket = conn.socket;
  }

  writeHead(statusCode: number, reason?: any, headers?: any): this {
    if (this.headersSent) {
      throw new __HttpError("Cannot write headers after they are sent to the client", "ERR_HTTP_HEADERS_SENT");
    }
    __checkStatus(statusCode);
    let fields = headers;
    if (typeof reason === "string") this.statusMessage = reason;
    else fields = reason;
    this.statusCode = statusCode | 0;
    if (Array.isArray(fields)) {
      for (let i = 0; i + 1 < fields.length; i += 2) this.setHeader(String(fields[i]), fields[i + 1]);
    } else if (fields !== undefined && fields !== null) {
      for (const name of Object.keys(fields)) this.setHeader(name, fields[name]);
    }
    this.__sendHead(-1);
    return this;
  }

  // the head a first write or end sends, as `writeHead(statusCode)`
  __implicitHead(length: number): void {
    __checkStatus(this.statusCode);
    this.statusCode = this.statusCode | 0;
    this.__sendHead(length);
  }

  // the head, framed by `length` when it is known (not -1)
  __sendHead(length: number): void {
    const req = this.req;
    const status = this.statusCode;
    const f = this.__fields;
    this.__bodyless = req.method === "HEAD" || status === 204 || status === 304 || (status >= 100 && status < 200);
    let keep = req.__keepAlive && !this.__conn.server.__closing;
    let framing = -2;
    let skip = "";
    if (this.__bodyless) {
      framing = -2;
    } else if (f.has("transfer-encoding") && __endsChunked(f.text("transfer-encoding"))) {
      skip = "transfer-encoding";
      framing = -1;
    } else if (f.has("content-length")) {
      framing = -2;
    } else if (length >= 0) {
      framing = length;
    } else if (req.httpVersion === "1.1") {
      framing = -1;
    } else {
      keep = false;
    }
    // the fields added here go on the wire only, as Node's do: getHeader() does not see them
    let added = "";
    if (f.has("connection")) {
      if (__lists(f.text("connection"), "close")) keep = false;
    } else {
      added += keep ? "Connection\0keep-alive\0" : "Connection\0close\0";
      if (keep && !f.has("keep-alive")) added += "Keep-Alive\0timeout=5\0";
    }
    if (this.sendDate && !f.has("date")) added += "Date\0" + new Date().toUTCString() + "\0";
    this.__chunked = framing === -1;
    this.__keep = keep;
    this.headersSent = true;
    if (this.__lost) return;
    const reason = this.statusMessage !== undefined ? this.statusMessage : STATUS_CODES[String(status)];
    const left = __torajs_net_head(this.__id, status, reason === undefined ? "unknown" : reason, "", f.packed(skip) + added, framing);
    if (left === __REFUSED) {
      this.headersSent = false;
      throw new __HttpTypeError("Invalid character in header content", "ERR_INVALID_CHAR");
    }
    if (left === __GONE) this.__lost = true;
  }

  flushHeaders(): void {
    if (!this.headersSent) this.__implicitHead(-1);
  }

  write(chunk: any, encoding?: any, cb?: any): boolean {
    if (this.writableEnded) throw __writeAfterEnd();
    const p = __piece(chunk, typeof encoding === "function" ? undefined : encoding);
    if (!this.headersSent) this.__implicitHead(-1);
    const left = this.__out(p, false);
    if (this.__lost) this.__drop();
    return this.__wrote(left, typeof encoding === "function" ? encoding : cb);
  }

  end(chunk?: any, encoding?: any, cb?: any): this {
    if (this.writableEnded) return this;
    const p = __endPiece(chunk, encoding);
    if (!this.headersSent) this.__implicitHead(p.size);
    this.__out(p, true);
    this.__finishing(__endDone(chunk, encoding, cb));
    if (this.__lost) {
      this.__drop();
      return this;
    }
    __tick(() => {
      this.writableFinished = true;
      this.emit("finish");
      this.__conn.server.__answered(this.__conn, this.__keep);
      this.__close();
    });
    return this;
  }

  // the peer hung up before the response ended: what is written after
  // is dropped, and the response closes
  __drop(): void {
    this.__lost = true;
    if (this.destroyed) return;
    this.destroyed = true;
    __tick(() => this.__close());
  }

  // the response closes, then its request: a request's stream stays
  // open past its end until then
  __close(): void {
    if (this.__closed) return;
    this.__closed = true;
    this.emit("close");
    this.req.destroy();
  }

  setTimeout(ms: number, cb?: any): this {
    throw __notImplemented("setTimeout()");
  }

  writeContinue(): void {
    throw __notImplemented("writeContinue()");
  }

  writeProcessing(): void {
    throw __notImplemented("writeProcessing()");
  }
}

// a status code is truncated to an int32 and must then be 100..999
function __checkStatus(statusCode: number): void {
  const code = statusCode | 0;
  if (code < 100 || code > 999) {
    throw new __HttpRangeError("Invalid status code: " + String(statusCode), "ERR_HTTP_INVALID_STATUS_CODE");
  }
}

export type RequestListener = (req: IncomingMessage, res: ServerResponse) => void;

export class Server extends EventEmitter {
  listening: boolean = false;
  maxHeadersCount: number | null = null;
  __id: number = -1;
  __host: string = "";
  __conns: Map<number, __Conn> = new Map();
  __closing: boolean = false;

  constructor(options?: any, handler?: any) {
    super();
    const listener = typeof options === "function" ? options : handler;
    if (typeof listener === "function") this.on("request", listener);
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
    const p = port === undefined || port === null ? 0 : Number(port);
    if (!(p >= 0 && p < 65536 && p === Math.floor(p))) {
      throw new __HttpRangeError("options.port should be >= 0 and < 65536. Received " + String(port) + ".", "ERR_SOCKET_BAD_PORT");
    }
    const h: string = host === undefined || host === null ? "" : String(host);
    if (cb !== undefined) this.once("listening", cb);
    const id = __torajs_net_listen(h, p, backlog);
    if (id === -1e6) throw __notImplemented("listen() on a host name (" + h + ")");
    if (id < 0) {
      const e = __sysError("listen", __torajs_net_code(-id), -id, h === "" ? "0.0.0.0" : h, p);
      __tick(() => {
        this.emit("error", e);
      });
      return this;
    }
    this.__id = id;
    this.__host = h === "" ? "0.0.0.0" : h === "localhost" ? "127.0.0.1" : h;
    this.__closing = false;
    this.listening = true;
    __listeners.set(id, this);
    __pumpOn();
    __tick(() => {
      this.emit("listening");
    });
    return this;
  }

  address(): any {
    if (!this.listening) return null;
    return { address: this.__host, family: "IPv4", port: __torajs_net_local_port(this.__id) };
  }

  close(cb?: any): this {
    if (typeof cb === "function") {
      if (!this.listening) {
        __tick(() => cb(new __HttpError("Server is not running.", "ERR_SERVER_NOT_RUNNING")));
      } else {
        this.once("close", cb);
      }
    }
    if (!this.listening) return this;
    this.listening = false;
    this.__closing = true;
    if (__listeners.delete(this.__id)) __torajs_net_close(this.__id);
    this.closeIdleConnections();
    this.__maybeClosed();
    return this;
  }

  closeIdleConnections(): void {
    for (const conn of Array.from(this.__conns.values())) {
      if (!conn.busy) conn.__drop();
    }
  }

  closeAllConnections(): void {
    for (const conn of Array.from(this.__conns.values())) conn.__drop();
  }

  setTimeout(ms: number, cb?: any): this {
    throw __notImplemented("setTimeout()");
  }

  ref(): this {
    throw __notImplemented("ref()");
  }

  unref(): this {
    throw __notImplemented("unref()");
  }

  __maybeClosed(): void {
    if (this.__closing && !this.listening && this.__conns.size === 0) {
      this.__closing = false;
      __tick(() => {
        this.emit("close");
      });
    }
  }

  __accept(id: number): void {
    const socket = new __Socket();
    const conn = new __Conn(id, this, socket);
    socket.__conn = conn;
    this.__conns.set(id, conn);
    __accepted.set(id, conn);
    this.emit("connection", socket);
  }

  __request(conn: __Conn, ev: string[]): void {
    const req = new IncomingMessage();
    req.method = ev[3];
    req.url = ev[4];
    req.socket = conn.socket;
    req._readableState.autoDestroy = false;
    __fillMessage(req, ev, 5);
    const res = new ServerResponse(req, conn);
    if (conn.busy) {
      conn.waiting.push(res);
      return;
    }
    this.__start(conn, res);
  }

  __start(conn: __Conn, res: ServerResponse): void {
    conn.busy = true;
    conn.cur = res;
    this.emit("request", res.req, res);
  }

  // a response on `conn` has ended
  __answered(conn: __Conn, keep: boolean): void {
    conn.busy = false;
    conn.cur = null;
    if (!this.__conns.has(conn.id)) return;
    if (!keep) {
      conn.__drop();
      return;
    }
    const next = conn.waiting.shift();
    if (next !== undefined) {
      this.__start(conn, next);
    } else if (this.__closing) {
      conn.__drop();
    }
  }

  __connGone(conn: __Conn): void {
    this.__conns.delete(conn.id);
    this.__maybeClosed();
  }
}

export function createServer(options?: any, handler?: RequestListener): Server {
  return new Server(options, handler);
}
"#;
