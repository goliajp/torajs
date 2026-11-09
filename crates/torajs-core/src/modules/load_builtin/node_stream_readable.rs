//! The `stream` module's source, part two: the legacy `Stream` base
//! and `Readable`, following Node's flowing / paused state machine
//! (`push`, `read`, `pause` / `resume`, the `data`, `readable` and
//! `end` events, `pipe`, `unshift` and the async iterator).

pub(super) const SRC: &str = r#"
export class Stream extends EventEmitter {
  constructor(opts?: any) {
    super();
  }

  // the states a stream kind keeps; a plain Stream keeps neither
  __rstate(): ReadableState | null {
    return null;
  }
  __wstate(): WritableState | null {
    return null;
  }

  // the writable side's hooks, which a writable kind routes to its own
  // `_write` and `_final`
  __writeChunk(chunk: any, encoding: any, cb: (err?: any) => void): void {
    throw __errNotImplemented("_write()");
  }
  __finalCall(cb: (err?: any) => void): void {
    cb();
  }

  _destroy(err: any, cb: (err?: any) => void): void {
    cb(err);
  }

  destroy(err?: any, cb?: (err?: any) => void): this {
    // a Writable's buffered writes and `end` callbacks fail once it is
    // destroyed; a Duplex keeps the plain destroy, as in Node. The
    // prototype chain decides, as `instanceof Writable` holds for a Duplex
    if (Reflect.apply(Function.prototype[Symbol.hasInstance], Writable, [this])) {
      const st = this._writableState;
      if (!st.destroyed && (st.buffered.length > 0 || st.onFinished.length > 0)) __nextTick((): void => __errorBuffer(st));
    }
    __destroy(this, err, cb);
    return this;
  }

  // a class getter's type is inferred, as a `typeof` type query does
  // not parse
  static get Readable() {
    return Readable;
  }
  static get Writable() {
    return Writable;
  }
  static get Duplex() {
    return Duplex;
  }
  static get Transform() {
    return Transform;
  }
  static get PassThrough() {
    return PassThrough;
  }
  static get Stream() {
    return Stream;
  }
  static get pipeline(): (...args: any[]) => any {
    return pipeline;
  }
  static get finished(): (stream: Stream, opts: any, cb?: any) => () => void {
    return finished;
  }
  static get promises(): {
    pipeline: (...streams: any[]) => Promise<void>;
    finished: (stream: Stream, opts?: any) => Promise<void>;
  } {
    return promises;
  }
}

function __emitReadable(s: Readable): void {
  const st = s._readableState;
  st.needReadable = false;
  if (!st.emittedReadable) {
    st.emittedReadable = true;
    __nextTick((): void => __emitReadableNow(s));
  }
}

function __emitReadableNow(s: Readable): void {
  const st = s._readableState;
  if (!st.destroyed && st.errored === null && (st.length > 0 || st.ended)) {
    s.emit("readable");
    st.emittedReadable = false;
  }
  st.needReadable = st.flowing !== true && !st.ended && st.length <= st.highWaterMark;
  __flow(s);
}

function __maybeReadMore(s: Readable, st: ReadableState): void {
  if (st.readingMore) return;
  st.readingMore = true;
  __nextTick((): void => {
    while (!st.reading && !st.ended && (st.length < st.highWaterMark || (st.flowing === true && st.length === 0))) {
      const len = st.length;
      s.read(0);
      if (len === st.length) break;
    }
    st.readingMore = false;
  });
}

function __howMuchToRead(n: number, st: ReadableState): number {
  if (n <= 0 || (st.length === 0 && st.ended)) return 0;
  if (st.objectMode) return 1;
  if (Number.isNaN(n)) {
    if (st.flowing === true && st.length > 0) return __chunkLength(st.buffer[0]);
    return st.length;
  }
  if (n <= st.length) return n;
  return st.ended ? st.length : 0;
}

function __fromList(n: number, st: ReadableState): any {
  if (st.length === 0) return null;
  if (st.objectMode) return st.buffer.shift();
  const first = st.buffer[0];
  if (n >= st.length) {
    const all = st.buffer;
    st.buffer = [];
    return all.length === 1 ? first : __concat(all, st);
  }
  if (n < __chunkLength(first)) {
    st.buffer[0] = first.slice(n);
    return first.slice(0, n);
  }
  if (n === __chunkLength(first)) return st.buffer.shift();
  const parts: any[] = [];
  let left = n;
  while (left > 0) {
    const c = st.buffer[0];
    const len = __chunkLength(c);
    if (len <= left) {
      parts.push(st.buffer.shift());
      left -= len;
    } else {
      parts.push(c.slice(0, left));
      st.buffer[0] = c.slice(left);
      left = 0;
    }
  }
  return __concat(parts, st);
}

// a byte stream's buffer holds strings exactly when it decodes
function __concat(parts: any[], st: ReadableState): any {
  if (st.decoding) return parts.join("");
  let total = 0;
  for (const p of parts) total += p.length;
  const out = new Uint8Array(total);
  let at = 0;
  for (const p of parts) {
    out.set(p, at);
    at += p.length;
  }
  return out;
}

function __endReadable(s: Readable): void {
  const st = s._readableState;
  if (st.endEmitted) return;
  st.ended = true;
  __nextTick((): void => {
    if (st.errored !== null || st.closeEmitted || st.endEmitted || st.length !== 0) return;
    st.endEmitted = true;
    s.emit("end");
    const w = __ws(s);
    if (w !== null && (s as any).allowHalfOpen === false && !w.ending && !w.destroyed) (s as any).end();
    if (st.autoDestroy) {
      if (w === null || (w.autoDestroy && w.finished)) s.destroy();
    }
  });
}

function __flow(s: Readable): void {
  const st = s._readableState;
  while (st.flowing === true && s.read() !== null);
}

export class Readable extends Stream {
  _readableState: ReadableState;
  private __readImpl: any = undefined;
  private __destroyImpl: any = undefined;

  constructor(opts?: any) {
    super(opts);
    this._readableState = __readState(opts, false);
    this.__readOpts(opts);
  }

  // the options a Duplex shares with a Readable
  protected __readOpts(opts: any): void {
    if (opts === undefined || opts === null) return;
    if (typeof opts.read === "function") this.__readImpl = opts.read;
    if (typeof opts.destroy === "function") this.__destroyImpl = opts.destroy;
  }

  __rstate(): ReadableState | null {
    return this._readableState;
  }

  static from(iterable: any, opts?: any): Readable {
    return __from(iterable, opts);
  }

  _read(size: number): void {
    const f = this.__readImpl;
    if (f === undefined) throw __errNotImplemented("_read()");
    Reflect.apply(f, this, [size]);
  }

  _destroy(err: any, cb: (err?: any) => void): void {
    const f = this.__destroyImpl;
    if (f === undefined) cb(err);
    else Reflect.apply(f, this, [err, cb]);
  }

  push(chunk: any, encoding?: string): boolean {
    return __readableAddChunk(this, chunk, encoding, false);
  }

  unshift(chunk: any, encoding?: string): boolean {
    return __readableAddChunk(this, chunk, encoding, true);
  }

  read(size?: number): any {
    const st = this._readableState;
    let n = size === undefined ? NaN : size;
    const nOrig = n;
    if (n > st.highWaterMark) st.highWaterMark = n;
    if (n !== 0) st.emittedReadable = false;
    if (n === 0 && st.needReadable && ((st.highWaterMark !== 0 ? st.length >= st.highWaterMark : st.length > 0) || st.ended)) {
      if (st.length === 0 && st.ended) __endReadable(this);
      else __emitReadable(this);
      return null;
    }
    n = __howMuchToRead(n, st);
    if (n === 0 && st.ended) {
      if (st.length === 0) __endReadable(this);
      return null;
    }
    let doRead = st.needReadable;
    if (st.length === 0 || st.length - n < st.highWaterMark) doRead = true;
    if (st.ended || st.reading || st.destroyed || st.errored !== null) {
      doRead = false;
    } else if (doRead) {
      st.reading = true;
      st.sync = true;
      if (st.length === 0) st.needReadable = true;
      try {
        // the unary plus keeps the argument a number on every lowering
        // of this method, an `any` receiver's among them
        this._read(+st.highWaterMark);
      } catch (e) {
        __errorOrDestroy(this, e);
      }
      st.sync = false;
      if (!st.reading) n = __howMuchToRead(nOrig, st);
    }
    let ret: any = null;
    if (n > 0) ret = __fromList(n, st);
    if (ret === null) {
      st.needReadable = st.length <= st.highWaterMark;
      n = 0;
    } else {
      st.length -= n;
    }
    if (st.length === 0) {
      if (!st.ended) st.needReadable = true;
      if (nOrig !== n && st.ended) __endReadable(this);
    }
    if (ret !== null && !st.errorEmitted && !st.closeEmitted) {
      st.dataEmitted = true;
      this.emit("data", ret);
    }
    return ret;
  }

  on(type: EventName, listener: Listener): this {
    super.on(type, listener);
    const st = this._readableState;
    if (type === "data") {
      st.readableListening = this.listenerCount("readable") > 0;
      if (st.flowing !== false) this.resume();
    } else if (type === "readable") {
      if (!st.endEmitted && !st.readableListening) {
        st.readableListening = true;
        st.needReadable = true;
        st.flowing = false;
        st.emittedReadable = false;
        if (st.length > 0) __emitReadable(this);
        else if (!st.reading) __nextTick((): void => {
          this.read(0);
        });
      }
    }
    return this;
  }

  addListener(type: EventName, listener: Listener): this {
    return this.on(type, listener);
  }

  removeListener(type: EventName, listener: Listener): this {
    super.removeListener(type, listener);
    if (type === "readable") __nextTick((): void => __updateReadableListening(this));
    return this;
  }

  off(type: EventName, listener: Listener): this {
    return this.removeListener(type, listener);
  }

  resume(): this {
    const st = this._readableState;
    if (st.flowing !== true) {
      st.flowing = !st.readableListening;
      if (!st.resumeScheduled) {
        st.resumeScheduled = true;
        __nextTick((): void => {
          if (!st.reading) this.read(0);
          st.resumeScheduled = false;
          this.emit("resume");
          __flow(this);
          if (st.flowing === true && !st.reading) this.read(0);
        });
      }
    }
    st.paused = false;
    return this;
  }

  pause(): this {
    const st = this._readableState;
    if (st.flowing !== false) {
      st.flowing = false;
      this.emit("pause");
    }
    st.paused = true;
    return this;
  }

  isPaused(): boolean {
    return this._readableState.paused || this._readableState.flowing === false;
  }

  setEncoding(enc: string): this {
    const st = this._readableState;
    __checkDecoding(enc);
    st.decoding = true;
    st.encoding = "utf8";
    __decodeBuffered(st);
    return this;
  }

  pipe(dest: any, opts?: any): any {
    return __pipe(this, dest, opts);
  }

  unpipe(dest?: any): this {
    __unpipe(this, dest);
    return this;
  }

  get readable(): boolean {
    const st = this._readableState;
    return !st.destroyed && st.errored === null && !st.endEmitted;
  }
  get readableEnded(): boolean {
    return this._readableState.endEmitted;
  }
  get readableFlowing(): boolean | null {
    return this._readableState.flowing;
  }
  get readableLength(): number {
    return this._readableState.length;
  }
  get readableHighWaterMark(): number {
    return this._readableState.highWaterMark;
  }
  get readableObjectMode(): boolean {
    return this._readableState.objectMode;
  }
  get destroyed(): boolean {
    return this._readableState.destroyed;
  }
  get closed(): boolean {
    return this._readableState.closed;
  }
  get errored(): any {
    return this._readableState.errored;
  }

  [Symbol.asyncIterator]() {
    return __iterate(this);
  }
}

function __updateReadableListening(s: Readable): void {
  const st = s._readableState;
  st.readableListening = s.listenerCount("readable") > 0;
  if (st.resumeScheduled && !st.paused) st.flowing = true;
  else if (s.listenerCount("data") > 0) s.resume();
  else if (!st.readableListening) st.flowing = null;
}
"#;
