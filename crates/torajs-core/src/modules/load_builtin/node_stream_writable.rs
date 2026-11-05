//! The `stream` module's source, part three: `Writable` (buffered
//! writes, `drain`, `end`, `final`, `finish`), and `Duplex`,
//! `Transform` and `PassThrough`, which add the writable side to a
//! `Readable`. A `Duplex` is not `instanceof Writable`.

pub(super) const SRC: &str = r#"
function __write(s: Stream, st: WritableState, chunk: any, encoding: any, cb: any): any {
  if (typeof encoding === "function") {
    cb = encoding;
    encoding = null;
  }
  if (typeof cb !== "function") cb = __nop;
  if (chunk === null) throw __err("ERR_STREAM_NULL_VALUES");
  if (!st.objectMode) {
    if (typeof chunk === "string") {
      const enc = encoding === null || encoding === undefined ? st.defaultEncoding : encoding;
      __checkEncoding(enc, !st.decodeStrings);
      encoding = st.decodeStrings ? "buffer" : enc;
    } else if (chunk instanceof Uint8Array) {
      __checkEncoding(encoding, true);
      encoding = "buffer";
    } else {
      throw __errChunkType(chunk);
    }
  }
  let err: any = null;
  if (st.ending) err = __err("ERR_STREAM_WRITE_AFTER_END");
  else if (st.destroyed) err = __errDestroyed("write");
  if (err !== null) {
    const done = cb;
    __nextTick((): void => done(err));
    __errorOrDestroy(s, err);
    return err;
  }
  st.pendingcb++;
  const len = st.objectMode ? 1 : __chunkLength(chunk);
  st.length += len;
  const ret = st.length < st.highWaterMark;
  if (!ret) st.needDrain = true;
  if (st.writing || st.errored !== null) {
    st.buffered.push({ chunk: chunk, encoding: encoding, callback: cb });
  } else {
    __doWrite(s, st, len, chunk, encoding, cb);
  }
  return ret && st.errored === null && !st.destroyed;
}

function __doWrite(s: Stream, st: WritableState, len: number, chunk: any, encoding: any, cb: any): void {
  st.writelen = len;
  st.writecb = cb;
  st.writing = true;
  st.sync = true;
  if (st.destroyed) __onwrite(s, st, __errDestroyed("write"));
  else s.__writeChunk(chunk, encoding, (err?: any): void => __onwrite(s, st, err));
  st.sync = false;
}

function __onwrite(s: Stream, st: WritableState, er: any): void {
  const sync = st.sync;
  const cb = st.writecb;
  if (cb === null) {
    __errorOrDestroy(s, __err("ERR_MULTIPLE_CALLBACK"));
    return;
  }
  st.writing = false;
  st.writecb = null;
  st.length -= st.writelen;
  st.writelen = 0;
  if (er !== undefined && er !== null) {
    if (st.errored === null) st.errored = er;
    const fail = (): void => {
      st.pendingcb--;
      cb(er);
      __errorBuffer(st);
      __errorOrDestroy(s, er);
    };
    if (sync) __nextTick(fail);
    else fail();
    return;
  }
  if (st.buffered.length > 0) __clearBuffer(s, st);
  if (sync) {
    const info = st.afterWriteTick;
    if (info !== null && info.cb === cb) {
      info.count++;
    } else {
      const next = { count: 1, cb: cb };
      st.afterWriteTick = next;
      __nextTick((): void => {
        st.afterWriteTick = null;
        __afterWrite(s, st, next.count, cb);
      });
    }
  } else {
    __afterWrite(s, st, 1, cb);
  }
}

function __afterWrite(s: Stream, st: WritableState, count: number, cb: any): void {
  if (!st.ending && !st.destroyed && st.length === 0 && st.needDrain) {
    st.needDrain = false;
    s.emit("drain");
  }
  while (count-- > 0) {
    st.pendingcb--;
    cb(null);
  }
  if (st.destroyed) __errorBuffer(st);
  __finishMaybe(s, st, false);
}

function __errorBuffer(st: WritableState): void {
  if (st.writing) return;
  const left = st.buffered;
  st.buffered = [];
  for (const b of left) {
    st.length -= st.objectMode ? 1 : __chunkLength(b.chunk);
    st.pendingcb--;
    b.callback(st.errored !== null ? st.errored : __errDestroyed("write"));
  }
  const fins = st.onFinished;
  st.onFinished = [];
  for (const f of fins) f(st.errored !== null ? st.errored : __errDestroyed("end"));
}

function __clearBuffer(s: Stream, st: WritableState): void {
  if (st.bufferProcessing || st.destroyed) return;
  st.bufferProcessing = true;
  let i = 0;
  const list = st.buffered;
  while (i < list.length && !st.writing) {
    const b = list[i++];
    __doWrite(s, st, st.objectMode ? 1 : __chunkLength(b.chunk), b.chunk, b.encoding, b.callback);
  }
  st.buffered = i === list.length ? [] : list.slice(i);
  st.bufferProcessing = false;
}

function __needFinish(st: WritableState): boolean {
  return st.ending && !st.destroyed && st.length === 0 && st.errored === null && st.buffered.length === 0 &&
    !st.finished && !st.writing && !st.errorEmitted && !st.closeEmitted;
}

function __callFinal(s: Stream, st: WritableState): void {
  let called = false;
  const onFinish = (err?: any): void => {
    if (called) {
      __errorOrDestroy(s, err !== undefined && err !== null ? err : __err("ERR_MULTIPLE_CALLBACK"));
      return;
    }
    called = true;
    st.pendingcb--;
    if (err !== undefined && err !== null) {
      const fins = st.onFinished;
      st.onFinished = [];
      for (const f of fins) f(err);
      __errorOrDestroy(s, err);
    } else if (__needFinish(st)) {
      st.prefinished = true;
      s.emit("prefinish");
      st.pendingcb++;
      __nextTick((): void => __finish(s, st));
    }
  };
  st.sync = true;
  st.pendingcb++;
  try {
    s.__finalCall(onFinish);
  } catch (e) {
    onFinish(e);
  }
  st.sync = false;
}

function __prefinish(s: Stream, st: WritableState): void {
  if (st.prefinished || st.finalCalled) return;
  if (!st.destroyed) {
    st.finalCalled = true;
    __callFinal(s, st);
  } else {
    st.prefinished = true;
    s.emit("prefinish");
  }
}

function __finishMaybe(s: Stream, st: WritableState, sync: boolean): void {
  if (!__needFinish(st)) return;
  __prefinish(s, st);
  if (st.pendingcb !== 0) return;
  if (sync) {
    st.pendingcb++;
    __nextTick((): void => {
      if (__needFinish(st)) __finish(s, st);
      else st.pendingcb--;
    });
  } else if (__needFinish(st)) {
    st.pendingcb++;
    __finish(s, st);
  }
}

function __finish(s: Stream, st: WritableState): void {
  st.pendingcb--;
  st.finished = true;
  const fins = st.onFinished;
  st.onFinished = [];
  for (const f of fins) f(null);
  s.emit("finish");
  if (st.autoDestroy) {
    const r = __rs(s);
    if (r === null || (r.autoDestroy && r.endEmitted)) s.destroy();
  }
}

function __end(s: Stream, st: WritableState, chunk: any, encoding: any, cb: any): void {
  if (typeof chunk === "function") {
    cb = chunk;
    chunk = null;
    encoding = null;
  } else if (typeof encoding === "function") {
    cb = encoding;
    encoding = null;
  }
  let err: any = null;
  if (chunk !== null && chunk !== undefined) {
    const ret = __write(s, st, chunk, encoding, __nop);
    if (ret instanceof Error) err = ret;
  }
  if (err !== null) {
    // the write already failed
  } else if (st.errored === null && !st.ending) {
    st.ending = true;
    __finishMaybe(s, st, true);
    st.ended = true;
  } else if (st.finished) {
    err = new StreamError("Cannot call end after a stream was finished", "ERR_STREAM_ALREADY_FINISHED");
  } else if (st.destroyed) {
    err = __errDestroyed("end");
  }
  if (typeof cb === "function") {
    const done = cb;
    if (err !== null || st.finished) __nextTick((): void => done(err));
    else st.onFinished.push(done);
  }
}

export class Writable extends Stream {
  _writableState: WritableState;
  private __writeImpl: any = undefined;
  private __finalImpl: any = undefined;
  private __destroyImpl: any = undefined;

  constructor(opts?: any) {
    super(opts);
    this._writableState = __writeState(opts, false);
    if (opts !== undefined && opts !== null) {
      if (typeof opts.write === "function") this.__writeImpl = opts.write;
      if (typeof opts.final === "function") this.__finalImpl = opts.final;
      if (typeof opts.destroy === "function") this.__destroyImpl = opts.destroy;
    }
  }

  __wstate(): WritableState | null {
    return this._writableState;
  }

  __writeChunk(chunk: any, encoding: any, cb: (err?: any) => void): void {
    this._write(chunk, encoding, cb);
  }

  __finalCall(cb: (err?: any) => void): void {
    this._final(cb);
  }

  _write(chunk: any, encoding: string, cb: (err?: any) => void): void {
    const f = this.__writeImpl;
    if (f === undefined) throw __errNotImplemented("_write()");
    f.call(this, chunk, encoding, cb);
  }

  _final(cb: (err?: any) => void): void {
    const f = this.__finalImpl;
    if (f === undefined) cb();
    else f.call(this, cb);
  }

  _destroy(err: any, cb: (err?: any) => void): void {
    const f = this.__destroyImpl;
    if (f === undefined) cb(err);
    else f.call(this, err, cb);
  }

  write(chunk: any, encoding?: any, cb?: any): boolean {
    return __write(this, this._writableState, chunk, encoding, cb) === true;
  }

  end(chunk?: any, encoding?: any, cb?: any): this {
    __end(this, this._writableState, chunk, encoding, cb);
    return this;
  }

  get writable(): boolean {
    const st = this._writableState;
    return !st.destroyed && st.errored === null && !st.ending && !st.ended;
  }
  get writableEnded(): boolean {
    return this._writableState.ending;
  }
  get writableFinished(): boolean {
    return this._writableState.finished;
  }
  get writableLength(): number {
    return this._writableState.length;
  }
  get writableNeedDrain(): boolean {
    const st = this._writableState;
    return !st.destroyed && !st.ending && st.needDrain;
  }
  get writableHighWaterMark(): number {
    return this._writableState.highWaterMark;
  }
  get writableObjectMode(): boolean {
    return this._writableState.objectMode;
  }
  get destroyed(): boolean {
    return this._writableState.destroyed;
  }
  get closed(): boolean {
    return this._writableState.closed;
  }
  get errored(): any {
    return this._writableState.errored;
  }
}

export class Duplex extends Readable {
  _writableState: WritableState;
  allowHalfOpen: boolean;
  private __writeImpl: any = undefined;
  private __finalImpl: any = undefined;

  constructor(opts?: any) {
    super(opts);
    this._readableState = __readState(opts, true);
    this._writableState = __writeState(opts, true);
    this.allowHalfOpen = !(opts !== undefined && opts !== null && opts.allowHalfOpen === false);
    if (opts !== undefined && opts !== null) {
      if (typeof opts.write === "function") this.__writeImpl = opts.write;
      if (typeof opts.final === "function") this.__finalImpl = opts.final;
    }
  }

  __wstate(): WritableState | null {
    return this._writableState;
  }

  __writeChunk(chunk: any, encoding: any, cb: (err?: any) => void): void {
    this._write(chunk, encoding, cb);
  }

  __finalCall(cb: (err?: any) => void): void {
    this._final(cb);
  }

  _write(chunk: any, encoding: string, cb: (err?: any) => void): void {
    const f = this.__writeImpl;
    if (f === undefined) throw __errNotImplemented("_write()");
    f.call(this, chunk, encoding, cb);
  }

  _final(cb: (err?: any) => void): void {
    const f = this.__finalImpl;
    if (f === undefined) cb();
    else f.call(this, cb);
  }

  write(chunk: any, encoding?: any, cb?: any): boolean {
    return __write(this, this._writableState, chunk, encoding, cb) === true;
  }

  end(chunk?: any, encoding?: any, cb?: any): this {
    __end(this, this._writableState, chunk, encoding, cb);
    return this;
  }

  get writable(): boolean {
    const st = this._writableState;
    return !st.destroyed && st.errored === null && !st.ending && !st.ended;
  }
  get writableEnded(): boolean {
    return this._writableState.ending;
  }
  get writableFinished(): boolean {
    return this._writableState.finished;
  }
  get writableLength(): number {
    return this._writableState.length;
  }
  get writableNeedDrain(): boolean {
    const st = this._writableState;
    return !st.destroyed && !st.ending && st.needDrain;
  }
}

export class Transform extends Duplex {
  private __transformImpl: any = undefined;
  private __flushImpl: any = undefined;
  private __pending: ((err?: any) => void) | null = null;

  constructor(opts?: any) {
    super(opts);
    this._readableState.sync = false;
    if (opts !== undefined && opts !== null) {
      if (typeof opts.transform === "function") this.__transformImpl = opts.transform;
      if (typeof opts.flush === "function") this.__flushImpl = opts.flush;
    }
  }

  _transform(chunk: any, encoding: string, cb: (err?: any, data?: any) => void): void {
    const f = this.__transformImpl;
    if (f === undefined) throw __errNotImplemented("_transform()");
    f.call(this, chunk, encoding, cb);
  }

  _flush(cb: (err?: any, data?: any) => void): void {
    const f = this.__flushImpl;
    if (f === undefined) cb();
    else f.call(this, cb);
  }

  _final(cb: (err?: any) => void): void {
    if (!this._readableState.destroyed) {
      this._flush((er?: any, data?: any): void => {
        if (er !== undefined && er !== null) {
          cb(er);
          return;
        }
        if (data !== undefined && data !== null) this.push(data);
        this.push(null);
        cb();
      });
    } else {
      this.push(null);
      cb();
    }
  }

  _write(chunk: any, encoding: string, callback: (err?: any) => void): void {
    const rs = this._readableState;
    const ws = this._writableState;
    const length = rs.length;
    this._transform(chunk, encoding, (err?: any, val?: any): void => {
      if (err !== undefined && err !== null) {
        callback(err);
        return;
      }
      if (val !== undefined && val !== null) this.push(val);
      if (ws.ended || length === rs.length || rs.length < rs.highWaterMark) callback();
      else this.__pending = callback;
    });
  }

  _read(size: number): void {
    const cb = this.__pending;
    if (cb !== null) {
      this.__pending = null;
      cb();
    }
  }
}

export class PassThrough extends Transform {
  constructor(opts?: any) {
    super(opts);
  }
  _transform(chunk: any, encoding: string, cb: (err?: any, data?: any) => void): void {
    cb(null, chunk);
  }
}
"#;
