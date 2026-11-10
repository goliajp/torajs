//! The source of the built-in `http` module, part four:
//! `ClientRequest`, `request`, `get`, `Agent` and the module object. A
//! request opens its connection when it is made and writes its head
//! with the first `write` or with `end`; one without a body that `end`
//! brings whole is sent with that body's `Content-Length`, one written
//! in pieces chunked, and `GET`, `HEAD`, `DELETE`, `OPTIONS`, `TRACE`
//! and `CONNECT` with no body unframed, as Node does. `Host` and
//! `Connection: close` are added unless set.
//!
//! A URL is read the way Node's `request` tells one from an options
//! object (an `href` and a `protocol`, no `auth` or `path`), so taking
//! one costs no reference to the `URL` class.

pub(super) const CLIENT_SRC: &str = r##"
export class ClientRequest extends OutgoingMessage {
  method: string;
  path: string;
  host: string;
  protocol: string = "http:";
  res: IncomingMessage | null = null;
  __port: number;

  constructor(opts: any, cb?: any) {
    super();
    this.method = opts.method === undefined ? "GET" : String(opts.method).toUpperCase();
    this.host = opts.hostname !== undefined ? String(opts.hostname) : opts.host !== undefined ? String(opts.host) : "localhost";
    this.__port = opts.port === undefined || opts.port === null || opts.port === "" ? 80 : Number(opts.port);
    this.path = opts.path !== undefined ? String(opts.path) : opts.pathname !== undefined ? String(opts.pathname) + (opts.search === undefined ? "" : String(opts.search)) : "/";
    const agent = opts.agent;
    if (agent !== undefined && agent !== false && agent !== null && agent !== globalAgent) {
      throw __notImplemented("request() through an Agent");
    }
    if (opts.timeout !== undefined) throw __notImplemented("setTimeout()");
    const given = opts.headers;
    if (Array.isArray(given)) {
      for (let i = 0; i + 1 < given.length; i += 2) this.setHeader(String(given[i]), given[i + 1]);
    } else if (given !== undefined && given !== null) {
      for (const name of Object.keys(given)) this.setHeader(name, given[name]);
    }
    if (typeof cb === "function") this.once("response", cb);
    const id = __torajs_net_connect(this.host, this.__port);
    if (id === -1e6) throw __notImplemented("request() to a host name (" + this.host + ")");
    if (id < 0) {
      const e = __sysError("connect", __torajs_net_code(-id), -id, this.host, this.__port);
      __tick(() => this.__error(e));
      return;
    }
    this.__id = id;
    __opened.set(id, this);
    __pumpOn();
  }

  // the head, framed by `length` when it is known (not -1)
  __sendHead(length: number): void {
    const f = this.__fields;
    if (!f.has("host")) f.set("Host", this.__port === 80 ? this.host : this.host + ":" + this.__port);
    const m = this.method;
    const bodiless = m === "GET" || m === "HEAD" || m === "DELETE" || m === "OPTIONS" || m === "TRACE" || m === "CONNECT";
    let framing = -2;
    let skip = "";
    if (f.has("transfer-encoding") && __endsChunked(f.text("transfer-encoding"))) {
      skip = "transfer-encoding";
      framing = -1;
    } else if (f.has("content-length")) {
      framing = -2;
    } else if (length > 0 || (length === 0 && !bodiless)) {
      framing = length;
    } else if (length < 0) {
      framing = -1;
    }
    this.__chunked = framing === -1;
    this.headersSent = true;
    if (this.__id < 0 || this.__lost) return;
    // on the wire only, as Node's is: getHeader() does not see it
    const added = f.has("connection") ? "" : "Connection\0close\0";
    const left = __torajs_net_head(this.__id, 0, m, this.path, f.packed(skip) + added, framing);
    if (left === __REFUSED) {
      throw new __HttpTypeError("Request path contains unescaped characters", "ERR_UNESCAPED_CHARACTERS");
    }
    // a connection gone already reports itself through its failed event
    if (left === __GONE) this.__lost = true;
  }

  flushHeaders(): void {
    if (!this.headersSent) this.__sendHead(-1);
  }

  write(chunk: any, encoding?: any, cb?: any): boolean {
    if (this.writableEnded) throw __writeAfterEnd();
    const p = __piece(chunk, typeof encoding === "function" ? undefined : encoding);
    if (!this.headersSent) this.__sendHead(-1);
    return this.__wrote(this.__out(p, false), typeof encoding === "function" ? encoding : cb);
  }

  end(chunk?: any, encoding?: any, cb?: any): this {
    if (this.writableEnded) return this;
    const p = __endPiece(chunk, encoding);
    if (!this.headersSent) this.__sendHead(p.size);
    this.__out(p, true);
    this.__finishing(__endDone(chunk, encoding, cb));
    __tick(() => {
      this.writableFinished = true;
      this.emit("finish");
    });
    return this;
  }

  destroy(err?: any): this {
    if (this.destroyed) return this;
    this.destroyed = true;
    if (this.__id >= 0 && __opened.delete(this.__id)) __torajs_net_close(this.__id);
    const answered = this.res !== null;
    __tick(() => {
      if (err !== undefined && err !== null) this.emit("error", err);
      else if (!answered) this.emit("error", __hangUp());
      this.emit("close");
    });
    return this;
  }

  abort(): void {
    this.destroy();
  }

  setTimeout(ms: number, cb?: any): this {
    throw __notImplemented("setTimeout()");
  }

  __error(e: any): void {
    this.destroyed = true;
    this.emit("error", e);
    this.emit("close");
  }

  __response(ev: string[]): void {
    __torajs_net_close(this.__id);
    const res = new IncomingMessage();
    res.statusCode = Number(ev[2]);
    res.statusMessage = ev[3];
    res.__fill(ev, 4);
    this.res = res;
    res.on("end", () => {
      this.emit("close");
    });
    if (this.listenerCount("response") === 0) {
      res.resume();
      return;
    }
    this.emit("response", res);
  }

  __failed(code: string, errno: number): void {
    if (code === "") {
      this.__error(__hangUp());
    } else if (code === "HPE") {
      const e: any = new Error("Parse Error");
      e.code = "HPE_INVALID";
      this.__error(e);
    } else {
      this.__error(__sysError("connect", code, errno, this.host, this.__port));
    }
  }
}

// Node's test for a URL among request()'s arguments
function __isUrl(input: any): boolean {
  return typeof input.href === "string" && typeof input.protocol === "string" && input.auth === undefined && input.path === undefined;
}

// `request(url)`, `request(url, options)` or `request(options)`, each
// with an optional response callback
function __requestOptions(given: any, options: any): any {
  const opts: any = {};
  let rest = options;
  let input = given;
  if (input !== undefined && input !== null && typeof input === "object" && __isUrl(input)) input = String(input.href);
  if (typeof input === "string") {
    const url = String(input);
    if (url.startsWith("https:")) throw __notImplemented("request() over https");
    if (!url.startsWith("http://")) {
      throw new __HttpTypeError('Protocol "' + url.split("//")[0] + '" not supported. Expected "http:"', "ERR_INVALID_PROTOCOL");
    }
    const tail = url.slice(7);
    let slash = -1;
    for (let i = 0; i < tail.length && slash < 0; i++) {
      const c = tail[i];
      if (c === "/" || c === "?" || c === "#") slash = i;
    }
    const authority = slash < 0 ? tail : tail.slice(0, slash);
    if (authority.indexOf("@") >= 0) throw __notImplemented("request() to a URL with credentials");
    const colon = authority.lastIndexOf(":");
    opts.hostname = colon < 0 ? authority : authority.slice(0, colon);
    if (colon >= 0) opts.port = Number(authority.slice(colon + 1));
    let path = slash < 0 ? "/" : tail.slice(slash);
    const hash = path.indexOf("#");
    if (hash >= 0) path = path.slice(0, hash);
    opts.path = path.startsWith("/") ? path : "/" + path;
  } else if (input !== undefined && input !== null && typeof input === "object") {
    rest = input;
  }
  if (rest !== undefined && rest !== null && typeof rest === "object") {
    for (const key of Object.keys(rest)) opts[key] = rest[key];
  }
  return opts;
}

export function request(input: any, options?: any, cb?: any): ClientRequest {
  const callback = typeof options === "function" ? options : cb;
  const rest = typeof options === "function" ? undefined : options;
  return new ClientRequest(__requestOptions(input, rest), callback);
}

export function get(input: any, options?: any, cb?: any): ClientRequest {
  const req = request(input, options, cb);
  req.end();
  return req;
}

// an Agent holds no pooled sockets here: a request through any but
// `globalAgent` throws ERR_METHOD_NOT_IMPLEMENTED
export class Agent extends EventEmitter {
  keepAlive: boolean;
  maxSockets: number;
  maxFreeSockets: number;
  options: any;
  constructor(options?: any) {
    super();
    const o = options === undefined || options === null ? {} : options;
    this.options = o;
    this.keepAlive = o.keepAlive === true;
    this.maxSockets = o.maxSockets === undefined ? Infinity : Number(o.maxSockets);
    this.maxFreeSockets = o.maxFreeSockets === undefined ? 256 : Number(o.maxFreeSockets);
  }

  destroy(): void {}
}

export const globalAgent: Agent = new Agent({ keepAlive: true });

export function validateHeaderName(name: string): void {
  __checkName(name);
}

export function validateHeaderValue(name: string, value: any): void {
  __checkValue(name, value);
}

// `any` because the compiler fails to lower a class-typed field of a module object read inside a function
function __anyOf(x: any): any {
  return x;
}

const __http = {
  Agent,
  ClientRequest,
  IncomingMessage,
  METHODS,
  OutgoingMessage,
  STATUS_CODES,
  Server,
  ServerResponse,
  createServer,
  get,
  globalAgent: __anyOf(globalAgent),
  maxHeaderSize,
  request,
  setMaxIdleHTTPParsers,
  validateHeaderName,
  validateHeaderValue,
};

export default __http;
"##;
