//! The source of the built-in `http` module, part two:
//! `OutgoingMessage`, what `ServerResponse` and `ClientRequest` share
//! (the headers set, `write`, `end`, back-pressure through `drain`),
//! the pieces of a body and the header checks. A bare
//! `OutgoingMessage` has no socket, so its first `write` or `end`
//! throws `ERR_METHOD_NOT_IMPLEMENTED` for `_implicitHeader()`, as
//! Node's does.
//!
//! The checks walk the characters instead of matching a pattern, so the
//! module links no regular-expression engine.

pub(super) const OUTGOING_SRC: &str = r#"
function __utf8Length(s: string): number {
  let n = 0;
  for (let i = 0; i < s.length; i++) {
    const c = s.charCodeAt(i);
    if (c < 0x80) n += 1;
    else if (c < 0x800) n += 2;
    else if (c >= 0xd800 && c <= 0xdbff && i + 1 < s.length && (s.charCodeAt(i + 1) & 0xfc00) === 0xdc00) {
      n += 4;
      i++;
    } else n += 3;
  }
  return n;
}

// the `flags` bits of a send
const __LATIN1 = 1;
const __CHUNK = 2;
const __LAST = 4;

// one piece of a body: a string and how it spells bytes, or the bytes
// themselves; and its byte count
class __Piece {
  data: string;
  bytes: Uint8Array | null;
  flags: number;
  size: number;
  constructor(data: string, bytes: Uint8Array | null, flags: number, size: number) {
    this.data = data;
    this.bytes = bytes;
    this.flags = flags;
    this.size = size;
  }
}

const __NOTHING = new __Piece("", null, 0, 0);

function __piece(chunk: any, encoding: any): __Piece {
  if (typeof chunk === "string") {
    const text = String(chunk);
    const enc = encoding === undefined || encoding === null ? "utf8" : String(encoding).toLowerCase();
    if (enc === "utf8" || enc === "utf-8") return new __Piece(text, null, 0, __utf8Length(text));
    if (enc === "latin1" || enc === "binary") return new __Piece(text, null, __LATIN1, text.length);
    throw new __HttpTypeError("not yet supported: the '" + enc + "' encoding", "ERR_METHOD_NOT_IMPLEMENTED");
  }
  if (chunk instanceof Uint8Array) {
    const bytes: Uint8Array = chunk;
    return new __Piece("", bytes, 0, bytes.length);
  }
  throw new __HttpTypeError(
    'The "chunk" argument must be of type string or an instance of Buffer or Uint8Array',
    "ERR_INVALID_ARG_TYPE",
  );
}

// the outgoing headers: each name as last set, by its lower case
class __Fields {
  names: Map<string, string> = new Map();
  values: Map<string, any> = new Map();

  set(name: string, value: any): void {
    const key = name.toLowerCase();
    this.names.set(key, name);
    this.values.set(key, value);
  }

  has(key: string): boolean {
    return this.values.has(key);
  }

  get(name: string): any {
    return this.values.get(name.toLowerCase());
  }

  text(key: string): string {
    return this.values.has(key) ? String(this.values.get(key)) : "";
  }

  remove(name: string): void {
    const key = name.toLowerCase();
    this.names.delete(key);
    this.values.delete(key);
  }

  object(): Record<string, any> {
    const out: Record<string, any> = {};
    for (const key of this.values.keys()) out[key] = this.values.get(key);
    return out;
  }

  // every name and value, each ended by a NUL, values as Latin-1; the
  // values of a `Cookie` array go on one line, joined by "; "
  packed(skip: string): string {
    const parts: string[] = [];
    for (const key of this.values.keys()) {
      if (key === skip) continue;
      const name = this.names.get(key) as string;
      const value = this.values.get(key);
      const list: any[] = !Array.isArray(value) ? [value] : key === "cookie" ? [value.join("; ")] : value;
      for (const v of list) {
        parts.push(name);
        parts.push("\0");
        parts.push(String(v));
        parts.push("\0");
      }
    }
    return parts.join("");
  }
}

// RFC 9110's tchar: a visible ASCII character but a delimiter
function __isToken(s: string): boolean {
  if (s.length === 0) return false;
  for (let i = 0; i < s.length; i++) {
    const c = s.charCodeAt(i);
    if (c <= 0x20 || c >= 0x7f) return false;
    if (c === 34 || c === 40 || c === 41 || c === 44 || c === 47) return false;
    if ((c >= 58 && c <= 64) || (c >= 91 && c <= 93) || c === 123 || c === 125) return false;
  }
  return true;
}

function __checkName(name: any): void {
  if (typeof name !== "string" || !__isToken(String(name))) {
    throw new __HttpTypeError("Header name must be a valid HTTP token [\"" + String(name) + "\"]", "ERR_INVALID_HTTP_TOKEN");
  }
}

function __validValue(s: string): boolean {
  for (let i = 0; i < s.length; i++) {
    const c = s.charCodeAt(i);
    if (c !== 9 && (c < 0x20 || c === 0x7f || c > 0xff)) return false;
  }
  return true;
}

function __checkValue(name: string, value: any): void {
  if (value === undefined) {
    throw new __HttpTypeError('Invalid value "undefined" for header "' + name + '"', "ERR_HTTP_INVALID_HEADER_VALUE");
  }
  const list: any[] = Array.isArray(value) ? value : [value];
  for (const v of list) {
    if (!__validValue(String(v))) {
      throw new __HttpTypeError('Invalid character in header content ["' + name + '"]', "ERR_INVALID_CHAR");
    }
  }
}

// whether a comma-separated field value lists `token`, in any case
function __lists(value: string, token: string): boolean {
  for (const part of value.split(",")) {
    if (part.trim().toLowerCase() === token) return true;
  }
  return false;
}

// whether a Transfer-Encoding value ends in `chunked`
function __endsChunked(value: string): boolean {
  return value.trimEnd().toLowerCase().endsWith("chunked");
}

export class OutgoingMessage extends EventEmitter {
  headersSent: boolean = false;
  writableEnded: boolean = false;
  writableFinished: boolean = false;
  writableNeedDrain: boolean = false;
  finished: boolean = false;
  destroyed: boolean = false;
  __fields: __Fields = new __Fields();
  // the socket's handle, -1 for none
  __id: number = -1;
  __chunked: boolean = false;
  __bodyless: boolean = false;
  // the socket went before the message was done with it
  __lost: boolean = false;

  constructor() {
    super();
  }

  setHeader(name: string, value: any): this {
    if (this.headersSent) {
      throw new __HttpError("Cannot set headers after they are sent to the client", "ERR_HTTP_HEADERS_SENT");
    }
    __checkName(name);
    __checkValue(name, value);
    this.__fields.set(name, value);
    return this;
  }

  getHeader(name: string): any {
    return this.__fields.get(name);
  }

  hasHeader(name: string): boolean {
    return this.__fields.has(name.toLowerCase());
  }

  removeHeader(name: string): void {
    if (this.headersSent) {
      throw new __HttpError("Cannot remove headers after they are sent to the client", "ERR_HTTP_HEADERS_SENT");
    }
    this.__fields.remove(name);
  }

  getHeaders(): Record<string, any> {
    return this.__fields.object();
  }

  getHeaderNames(): string[] {
    return Array.from(this.__fields.values.keys());
  }

  // send a piece; answers the output not yet written. A socket that
  // went marks the message lost.
  __out(p: __Piece, last: boolean): number {
    if (this.__id < 0 || this.__lost || this.__bodyless) return 0;
    let flags = p.flags;
    if (this.__chunked) {
      flags |= __CHUNK;
      if (last) flags |= __LAST;
    }
    if (p.size === 0 && !(last && this.__chunked)) return 0;
    const bytes = p.bytes;
    const left = bytes !== null ? __torajs_net_send_bytes(this.__id, bytes, flags) : __torajs_net_send(this.__id, p.data, flags);
    if (left === __GONE) {
      this.__lost = true;
      return 0;
    }
    return left;
  }

  // what a write answers once `left` bytes wait for the socket
  __wrote(left: number, done: any): boolean {
    if (typeof done === "function") __tick(() => done());
    if (this.__lost) return false;
    if (left >= __HIGH_WATER) {
      this.writableNeedDrain = true;
      return false;
    }
    return true;
  }

  // end() has sent its last piece
  __finishing(done: any): void {
    this.writableEnded = true;
    this.finished = true;
    if (typeof done === "function") this.once("finish", done);
  }

  __drained(): void {
    if (this.writableNeedDrain) {
      this.writableNeedDrain = false;
      this.emit("drain");
    }
  }

  // a bare message has no socket to write a head to
  write(chunk: any, encoding?: any, cb?: any): boolean {
    throw __notImplemented("_implicitHeader()");
  }

  end(chunk?: any, encoding?: any, cb?: any): this {
    throw __notImplemented("_implicitHeader()");
  }

  flushHeaders(): void {
    throw __notImplemented("_implicitHeader()");
  }

  addTrailers(headers: any): void {
    throw __notImplemented("addTrailers()");
  }
}

function __writeAfterEnd(): Error {
  return new __HttpError("write after end", "ERR_STREAM_WRITE_AFTER_END");
}

// end(chunk, encoding, cb) with either of the first two left out: the
// piece it ends with, and its callback
function __endPiece(chunk: any, encoding: any): __Piece {
  if (chunk === undefined || chunk === null || typeof chunk === "function") return __NOTHING;
  return __piece(chunk, typeof encoding === "function" ? undefined : encoding);
}

function __endDone(chunk: any, encoding: any, cb: any): any {
  if (typeof chunk === "function") return chunk;
  if (typeof encoding === "function") return encoding;
  return cb;
}
"#;
