//! The source of the built-in `stream` module, part one: the deferred
//! callback queue, Node's coded stream errors, the readable and
//! writable state records, and destruction shared by every stream
//! kind. Written in TypeScript over `node:events` and compiled with
//! the program that imports it; [`super::node_stream_chunk`],
//! [`super::node_stream_readable`],
//! [`super::node_stream_writable`], [`super::node_stream_transform`]
//! and [`super::node_stream_util`] hold the rest of the module.
//!
//! Chunks are strings, `Uint8Array`s or (in object mode) any value; a
//! byte stream refuses any other chunk. A Readable without an encoding
//! holds bytes (a pushed string becomes its UTF-8 bytes, `Uint8Array`
//! standing in for `Buffer`); with one, it holds strings decoded as
//! the bytes arrive. A string written to a Writable reaches `_write`
//! as the string, as tr has no `Buffer`, and its length counts UTF-16
//! code units. The only encoding is UTF-8: another encoding Node knows
//! is refused with `ERR_INVALID_ARG_VALUE`, an unknown one with
//! `ERR_UNKNOWN_ENCODING`. A deferred callback (Node's `process.nextTick`)
//! runs from one microtask that drains the queue, so it runs before
//! the microtasks queued after it but after those queued before it.
//! The legacy `Stream` base carries `destroy`, which Node's lacks.
//! Not provided: `Duplex.from`, the Web Streams conversions, `cork`,
//! `_writev`, `addAbortSignal` and `compose`.

pub(super) const SRC: &str = r#"import { EventEmitter, EventName, Listener } from "node:events";

let __ticks: (() => void)[] = [];
let __draining = false;

function __drain(): void {
  // callbacks queued while draining run in this same drain
  for (let i = 0; i < __ticks.length; i++) __ticks[i]();
  __ticks = [];
  __draining = false;
}

function __nextTick(fn: () => void): void {
  __ticks.push(fn);
  if (!__draining) {
    __draining = true;
    queueMicrotask(__drain);
  }
}

class StreamError extends Error {
  code: string;
  constructor(message: string, code: string) {
    super(message);
    this.code = code;
  }
  toString(): string {
    return this.name + " [" + this.code + "]: " + this.message;
  }
}

class StreamTypeError extends TypeError {
  code: string;
  constructor(message: string, code: string) {
    super(message);
    this.code = code;
  }
  toString(): string {
    return this.name + " [" + this.code + "]: " + this.message;
  }
}

function __err(code: string): Error {
  switch (code) {
    case "ERR_STREAM_PREMATURE_CLOSE":
      return new StreamError("Premature close", code);
    case "ERR_STREAM_PUSH_AFTER_EOF":
      return new StreamError("stream.push() after EOF", code);
    case "ERR_STREAM_WRITE_AFTER_END":
      return new StreamError("write after end", code);
    case "ERR_MULTIPLE_CALLBACK":
      return new StreamError("Callback called multiple times", code);
    case "ERR_STREAM_NULL_VALUES":
      return new StreamTypeError("May not write null values to stream", code);
    case "ERR_MISSING_ARGS":
      return new StreamTypeError('The "streams" argument must be specified', code);
  }
  return new StreamError(code, code);
}

function __errDestroyed(what: string): Error {
  return new StreamError("Cannot call " + what + " after a stream was destroyed", "ERR_STREAM_DESTROYED");
}

function __errNotImplemented(what: string): Error {
  return new StreamError("The " + what + " method is not implemented", "ERR_METHOD_NOT_IMPLEMENTED");
}

function __nop(): void {}

function __chunkLength(chunk: any): number {
  return chunk.length;
}

// the WHATWG UTF-8 decoder, one byte at a time, so a sequence cut at a
// chunk boundary resumes with the next chunk; a malformed sequence
// decodes as U+FFFD. A Readable's state is its decoder, rather than
// holding one in a field, which the any lane cannot read through
class __Utf8Decoder {
  cp = 0;
  needed = 0;
  seen = 0;
  lower = 0x80;
  upper = 0xbf;

  decode(bytes: Uint8Array): string {
    let out = "";
    let i = 0;
    while (i < bytes.length) {
      const b = bytes[i];
      if (this.needed === 0) {
        i++;
        if (b < 0x80) out += String.fromCharCode(b);
        else if (b >= 0xc2 && b <= 0xdf) {
          this.needed = 1;
          this.cp = b & 0x1f;
        } else if (b >= 0xe0 && b <= 0xef) {
          if (b === 0xe0) this.lower = 0xa0;
          if (b === 0xed) this.upper = 0x9f;
          this.needed = 2;
          this.cp = b & 0x0f;
        } else if (b >= 0xf0 && b <= 0xf4) {
          if (b === 0xf0) this.lower = 0x90;
          if (b === 0xf4) this.upper = 0x8f;
          this.needed = 3;
          this.cp = b & 0x07;
        } else out += "�";
        continue;
      }
      if (b < this.lower || b > this.upper) {
        // the byte starts over without being consumed
        this.decodeReset();
        out += "�";
        continue;
      }
      i++;
      this.lower = 0x80;
      this.upper = 0xbf;
      this.cp = (this.cp << 6) | (b & 0x3f);
      this.seen++;
      if (this.seen === this.needed) {
        out += String.fromCodePoint(this.cp);
        this.decodeReset();
      }
    }
    return out;
  }

  decodeEnd(): string {
    if (this.needed === 0) return "";
    this.decodeReset();
    return "�";
  }

  decodeReset(): void {
    this.cp = 0;
    this.needed = 0;
    this.seen = 0;
    this.lower = 0x80;
    this.upper = 0xbf;
  }
}

class ReadableState extends __Utf8Decoder {
  objectMode: boolean;
  highWaterMark: number;
  buffer: any[] = [];
  length = 0;
  flowing: boolean | null = null;
  ended = false;
  endEmitted = false;
  reading = false;
  sync = true;
  needReadable = false;
  emittedReadable = false;
  readableListening = false;
  resumeScheduled = false;
  paused = false;
  readingMore = false;
  dataEmitted = false;
  autoDestroy = true;
  emitClose = true;
  destroyed = false;
  closed = false;
  closeEmitted = false;
  errored: any = null;
  errorEmitted = false;
  encoding: string | null = null;
  decoding = false;
  pipes: any[] = [];
  awaitDrain: any[] = [];
  constructor(objectMode: boolean, highWaterMark: number) {
    super();
    this.objectMode = objectMode;
    this.highWaterMark = highWaterMark;
  }
}

class WritableState {
  objectMode: boolean;
  highWaterMark: number;
  length = 0;
  writing = false;
  sync = true;
  bufferProcessing = false;
  buffered: any[] = [];
  writecb: any = null;
  writelen = 0;
  afterWriteTick: any = null;
  pendingcb = 0;
  ending = false;
  ended = false;
  finished = false;
  needDrain = false;
  prefinished = false;
  finalCalled = false;
  autoDestroy = true;
  emitClose = true;
  destroyed = false;
  closed = false;
  closeEmitted = false;
  errored: any = null;
  errorEmitted = false;
  decodeStrings = true;
  defaultEncoding = "utf8";
  onFinished: any[] = [];
  constructor(objectMode: boolean, highWaterMark: number) {
    this.objectMode = objectMode;
    this.highWaterMark = highWaterMark;
  }
}

function __hwm(opts: any, objectMode: boolean, key: string): number {
  if (opts !== undefined && opts !== null) {
    const own = opts.highWaterMark;
    if (own !== undefined && own !== null) return Math.floor(own);
    const side = opts[key];
    if (side !== undefined && side !== null) return Math.floor(side);
  }
  return objectMode ? 16 : 65536;
}

function __readState(opts: any, duplex: boolean): ReadableState {
  let om = false;
  if (opts !== undefined && opts !== null) {
    om = opts.objectMode === true || (duplex && opts.readableObjectMode === true);
  }
  const s = new ReadableState(om, __hwm(opts, om, "readableHighWaterMark"));
  if (opts !== undefined && opts !== null) {
    if (opts.autoDestroy === false) s.autoDestroy = false;
    if (opts.emitClose === false) s.emitClose = false;
    const enc = opts.encoding;
    if (enc !== undefined && enc !== null && enc !== "" && enc !== false) {
      __checkDecoding(enc);
      s.decoding = true;
      s.encoding = "utf8";
    }
  }
  return s;
}

function __writeState(opts: any, duplex: boolean): WritableState {
  let om = false;
  if (opts !== undefined && opts !== null) {
    om = opts.objectMode === true || (duplex && opts.writableObjectMode === true);
  }
  const s = new WritableState(om, __hwm(opts, om, "writableHighWaterMark"));
  if (opts !== undefined && opts !== null) {
    if (opts.autoDestroy === false) s.autoDestroy = false;
    if (opts.emitClose === false) s.emitClose = false;
    if (opts.decodeStrings === false) s.decodeStrings = false;
    if (typeof opts.defaultEncoding === "string") s.defaultEncoding = opts.defaultEncoding;
  }
  return s;
}

// destruction, shared by every stream kind: a stream keeps a readable
// state, a writable state or both

function __rs(s: Stream): ReadableState | null {
  return s.__rstate();
}

function __ws(s: Stream): WritableState | null {
  return s.__wstate();
}

function __markErrored(s: Stream, err: any): void {
  if (err === undefined || err === null) return;
  const r = __rs(s);
  const w = __ws(s);
  if (w !== null && w.errored === null) w.errored = err;
  if (r !== null && r.errored === null) r.errored = err;
}

function __emitClose(s: Stream): void {
  const r = __rs(s);
  const w = __ws(s);
  if (w !== null) w.closeEmitted = true;
  if (r !== null) r.closeEmitted = true;
  if ((w !== null && w.emitClose) || (r !== null && r.emitClose)) s.emit("close");
}

function __emitError(s: Stream, err: any): void {
  const r = __rs(s);
  const w = __ws(s);
  if ((w !== null && w.errorEmitted) || (r !== null && r.errorEmitted)) return;
  if (w !== null) w.errorEmitted = true;
  if (r !== null) r.errorEmitted = true;
  s.emit("error", err);
}

function __destroy(s: Stream, err: any, cb: any): void {
  const r = __rs(s);
  const w = __ws(s);
  if ((w !== null && w.destroyed) || (r !== null && r.destroyed)) {
    if (typeof cb === "function") cb();
    return;
  }
  __markErrored(s, err);
  if (w !== null) w.destroyed = true;
  if (r !== null) r.destroyed = true;
  let called = false;
  const onDestroy = (e?: any): void => {
    if (called) return;
    called = true;
    __markErrored(s, e);
    if (w !== null) w.closed = true;
    if (r !== null) r.closed = true;
    if (typeof cb === "function") cb(e);
    if (e !== undefined && e !== null) {
      __nextTick((): void => {
        __emitError(s, e);
        __emitClose(s);
      });
    } else {
      __nextTick((): void => __emitClose(s));
    }
  };
  try {
    s._destroy(err === undefined ? null : err, onDestroy);
  } catch (e) {
    onDestroy(e);
  }
}

function __errorOrDestroy(s: Stream, err: any): void {
  const r = __rs(s);
  const w = __ws(s);
  if ((w !== null && w.destroyed) || (r !== null && r.destroyed)) return;
  if ((r !== null && r.autoDestroy) || (w !== null && w.autoDestroy)) {
    s.destroy(err);
    return;
  }
  __markErrored(s, err);
  __nextTick((): void => __emitError(s, err));
}
"#;
