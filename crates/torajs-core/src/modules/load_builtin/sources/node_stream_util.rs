//! The `stream` module's source, part five: `Readable.prototype.pipe`
//! and `unpipe`, the async iterator,
//! `Readable.from`, `finished` (end-of-stream), `pipeline` with a
//! callback, the `promises` object, and the default export. The
//! `stream/promises` module re-exports the promise forms.

pub(super) const SRC: &str = r#"
function __pipe(src: Readable, dest: any, opts: any): any {
  const st = src._readableState;
  st.pipes.push(dest);
  const doEnd = opts === undefined || opts === null || opts.end !== false;
  let ondrain: any = null;
  let cleanedUp = false;
  const ondata = (chunk: any): void => {
    if (dest.write(chunk) === false) pause();
  };
  const onend = (): void => {
    dest.end();
  };
  const unpipe = (): void => {
    src.unpipe(dest);
  };
  const endFn = doEnd ? onend : unpipe;
  const cleanup = (): void => {
    dest.removeListener("close", onclose);
    dest.removeListener("finish", onfinish);
    if (ondrain !== null) dest.removeListener("drain", ondrain);
    dest.removeListener("error", onerror);
    dest.removeListener("unpipe", onunpipe);
    src.removeListener("end", endFn);
    src.removeListener("data", ondata);
    cleanedUp = true;
    const ds = dest instanceof Stream ? __ws(dest) : null;
    if (ondrain !== null && st.awaitDrain.length > 0 && (ds === null || ds.needDrain)) ondrain();
  };
  const onunpipe = (readable: any, info: any): void => {
    if (readable === src && info !== undefined && info !== null && info.hasUnpiped === false) {
      info.hasUnpiped = true;
      cleanup();
    }
  };
  // a writer src waits on: src pauses until each such writer drains
  const pause = (): void => {
    if (!cleanedUp) {
      if (st.pipes.indexOf(dest) >= 0 && st.awaitDrain.indexOf(dest) < 0) st.awaitDrain.push(dest);
      src.pause();
    }
    if (ondrain === null) {
      ondrain = (): void => {
        const at = st.awaitDrain.indexOf(dest);
        if (at >= 0) st.awaitDrain.splice(at, 1);
        if (st.awaitDrain.length === 0 && src.listenerCount("data") > 0) src.resume();
      };
      dest.on("drain", ondrain);
    }
  };
  const onerror = (er: any): void => {
    unpipe();
    dest.removeListener("error", onerror);
    if (dest.listenerCount("error") === 0) {
      const ds = dest instanceof Stream ? __ws(dest) : null;
      if (ds !== null && !ds.errorEmitted) __errorOrDestroy(dest, er);
      else dest.emit("error", er);
    }
  };
  const onclose = (): void => {
    dest.removeListener("finish", onfinish);
    unpipe();
  };
  const onfinish = (): void => {
    dest.removeListener("close", onclose);
    unpipe();
  };
  if (st.endEmitted) __nextTick(endFn);
  else src.once("end", endFn);
  dest.on("unpipe", onunpipe);
  src.on("data", ondata);
  dest.prependListener("error", onerror);
  dest.once("close", onclose);
  dest.once("finish", onfinish);
  dest.emit("pipe", src);
  if (dest.writableNeedDrain === true) pause();
  else if (st.flowing !== true) src.resume();
  return dest;
}

function __unpipe(src: Readable, dest: any): void {
  const st = src._readableState;
  if (st.pipes.length === 0) return;
  if (dest === undefined || dest === null) {
    const dests = st.pipes;
    st.pipes = [];
    src.pause();
    for (const d of dests) d.emit("unpipe", src, { hasUnpiped: false });
    return;
  }
  const at = st.pipes.indexOf(dest);
  if (at < 0) return;
  st.pipes.splice(at, 1);
  if (st.pipes.length === 0) src.pause();
  dest.emit("unpipe", src, { hasUnpiped: false });
}

// the options Readable.from builds: object mode (and, over an
// iterator, a high-water mark of one) unless `opts` says otherwise
function __options(opts: any, one: boolean): any {
  const o: any = {};
  o.objectMode = true;
  if (one) o.highWaterMark = 1;
  if (opts !== undefined && opts !== null) {
    for (const k of Object.keys(opts)) o[k] = opts[k];
  }
  return o;
}

function __from(iterable: any, opts: any): Readable {
  if (typeof iterable === "string" || iterable instanceof Uint8Array) {
    let sent = false;
    const whole = __options(opts, false);
    whole.read = function (this: Readable): void {
      if (sent) return;
      sent = true;
      this.push(iterable);
      this.push(null);
    };
    return new Readable(whole);
  }
  let iterator: any;
  let isAsync = false;
  if (iterable !== null && iterable !== undefined && typeof iterable[Symbol.asyncIterator] === "function") {
    isAsync = true;
    iterator = iterable[Symbol.asyncIterator]();
  } else if (iterable !== null && iterable !== undefined && typeof iterable[Symbol.iterator] === "function") {
    iterator = iterable[Symbol.iterator]();
  } else {
    throw new StreamTypeError('The "iterable" argument must be an instance of Iterable.', "ERR_INVALID_ARG_TYPE");
  }
  let reading = false;
  async function close(error: any): Promise<void> {
    const hadError = error !== undefined && error !== null;
    if (hadError && typeof iterator.throw === "function") {
      const r = await iterator.throw(error);
      await r.value;
      if (r.done) return;
    }
    if (typeof iterator.return === "function") {
      const r = await iterator.return();
      await r.value;
    }
  }
  async function next(): Promise<void> {
    for (;;) {
      try {
        const r = isAsync ? await iterator.next() : iterator.next();
        if (r.done) {
          readable.push(null);
        } else {
          const v = r.value;
          const res = v !== null && v !== undefined && typeof v.then === "function" ? await v : v;
          if (res === null) {
            reading = false;
            throw __err("ERR_STREAM_NULL_VALUES");
          } else if (readable.push(res)) {
            continue;
          } else {
            reading = false;
          }
        }
      } catch (err) {
        readable.destroy(err);
      }
      break;
    }
  }
  const o = __options(opts, true);
  o.read = (): void => {
    if (!reading) {
      reading = true;
      next();
    }
  };
  o.destroy = (error: any, cb: (err?: any) => void): void => {
    close(error).then(
      (): void => __nextTick((): void => cb(error)),
      (e: any): void => __nextTick((): void => cb(e !== undefined && e !== null ? e : error)),
    );
  };
  const readable = new Readable(o);
  return readable;
}

function __destroyed(r: ReadableState | null, w: WritableState | null): boolean {
  return (r !== null && r.destroyed) || (w !== null && w.destroyed);
}

// what the `readable` and `writable` getters answer
function __readableNow(r: ReadableState | null): boolean {
  return r !== null && !r.destroyed && r.errored === null && !r.endEmitted;
}

function __writableNow(w: WritableState | null): boolean {
  return w !== null && !w.destroyed && w.errored === null && !w.ending;
}

// Node's isReadable / isWritable: null for a side the stream lacks
function __isReadable(r: ReadableState | null, w: WritableState | null): boolean | null {
  if (r === null) return null;
  if (__destroyed(r, w)) return false;
  return __readableNow(r) && !(r.endEmitted || (r.ended && r.length === 0));
}

function __isWritable(r: ReadableState | null, w: WritableState | null): boolean | null {
  if (w === null) return null;
  if (__destroyed(r, w)) return false;
  return __writableNow(w) && !w.ended;
}

// end-of-stream: `cb` runs once the stream has ended (readable side),
// finished (writable side) and closed, or failed. As in Node, the
// listeners stay after `cb` has run; the result detaches them
function __eos(stream: Stream, wantReadable: boolean, wantWritable: boolean, cb: (err?: any) => void): () => void {
  const r = __rs(stream);
  const w = __ws(stream);
  const readable = wantReadable && r !== null;
  const writable = wantWritable && w !== null;
  // the writable side's state answers for a duplex, as in Node
  const closes = w !== null ? w.autoDestroy && w.emitClose && !w.closed : r !== null && r.autoDestroy && r.emitClose && !r.closed;
  let willEmitClose = closes && (r !== null) === readable && (w !== null) === writable;
  let readableFinished = r !== null && (r.endEmitted || (r.ended && r.length === 0));
  let writableFinished = w !== null && (w.finished || (w.ended && w.length === 0));
  let called = false;
  const done = (err?: any): void => {
    if (called) return;
    called = true;
    Reflect.apply(cb, stream, [err]);
  };
  const onfinish = (): void => {
    writableFinished = true;
    if (__destroyed(r, w)) willEmitClose = false;
    if (willEmitClose && (!__readableNow(r) || readable)) return;
    if (!readable || readableFinished) done();
  };
  const onend = (): void => {
    readableFinished = true;
    if (__destroyed(r, w)) willEmitClose = false;
    if (willEmitClose && (!__writableNow(w) || writable)) return;
    if (!writable || writableFinished) done();
  };
  const onerror = (err: any): void => {
    done(err);
  };
  const erroredNow = (): any => {
    const e = r !== null ? r.errored : null;
    return e !== null ? e : w !== null ? w.errored : null;
  };
  const onclose = (): void => {
    const errored = erroredNow();
    if (errored !== null) {
      done(errored);
      return;
    }
    if (readable && !readableFinished && r !== null && !r.endEmitted && !(r.ended && r.length === 0)) {
      done(__err("ERR_STREAM_PREMATURE_CLOSE"));
      return;
    }
    if (writable && !writableFinished && w !== null && !w.finished && !(w.ended && w.length === 0)) {
      done(__err("ERR_STREAM_PREMATURE_CLOSE"));
      return;
    }
    done();
  };
  // the stream has already got as far as it will: no close event is coming
  const onclosed = (): void => {
    const errored = erroredNow();
    if (errored !== null) done(errored);
    else done();
  };
  const cleanup = (): void => {
    stream.removeListener("finish", onfinish);
    stream.removeListener("end", onend);
    stream.removeListener("error", onerror);
    stream.removeListener("close", onclose);
  };
  stream.on("finish", onfinish);
  stream.on("end", onend);
  stream.on("error", onerror);
  stream.on("close", onclose);
  const rNow = __isReadable(r, w);
  const wNow = __isWritable(r, w);
  if ((r !== null && r.closeEmitted) || (w !== null && w.closeEmitted)) {
    __nextTick(onclose);
  } else if ((w !== null && w.errorEmitted) || (r !== null && r.errorEmitted)) {
    if (!willEmitClose) __nextTick(onclosed);
  } else if (!readable && (!willEmitClose || rNow === true) && (writableFinished || wNow === false)) {
    __nextTick(onclosed);
  } else if (!writable && (!willEmitClose || wNow === true) && (readableFinished || rNow === false)) {
    __nextTick(onclosed);
  }
  return cleanup;
}

async function* __iterate(s: Readable): AsyncGenerator<any, void, unknown> {
  let wake: any = __nop;
  const onReadable = (): void => {
    const w = wake;
    wake = __nop;
    w();
  };
  s.on("readable", onReadable);
  // undefined while running, null once ended cleanly
  let error: any = undefined;
  const cleanup = __eos(s, true, false, (err?: any): void => {
    error = err !== undefined && err !== null ? err : null;
    onReadable();
  });
  try {
    while (true) {
      const chunk = s._readableState.destroyed ? null : s.read();
      if (chunk !== null) yield chunk;
      else if (error !== undefined && error !== null) throw error;
      else if (error === null) return;
      else await new Promise<void>((resolve: () => void): void => {
        wake = resolve;
      });
    }
  } finally {
    if (error === undefined || s._readableState.autoDestroy) {
      if (!s._readableState.destroyed) s.destroy(null);
    } else {
      s.off("readable", onReadable);
      cleanup();
    }
  }
}
export function finished(stream: Stream, opts: any, cb?: any): () => void {
  if (typeof opts === "function") {
    cb = opts;
    opts = undefined;
  }
  const o = opts !== undefined && opts !== null ? opts : {};
  const readable = o.readable !== undefined ? o.readable === true : __rs(stream) !== null;
  const writable = o.writable !== undefined ? o.writable === true : __ws(stream) !== null;
  // a typed callback in front of the caller's value, so the untyped
  // argument does not take a second, untyped copy of the whole watcher
  const f = cb;
  return __eos(stream, readable, writable, (err?: any): void => {
    Reflect.apply(f, stream, [err]);
  });
}

export function pipeline(...args: any[]): any {
  const callback = args.pop();
  if (typeof callback !== "function") {
    throw new StreamTypeError('The "streams[stream.length - 1]" property must be of type function.', "ERR_INVALID_ARG_TYPE");
  }
  const streams: any[] = args.length === 1 && Array.isArray(args[0]) ? args[0] : args;
  if (streams.length < 2) throw __err("ERR_MISSING_ARGS");
  let error: any = undefined;
  let finishCount = 0;
  const destroys: ((err: any) => void)[] = [];
  // what a clean finish detaches from a last stream that can still be
  // read; every other listener the pipeline added stays, as in Node
  const lastCleanup: (() => void)[] = [];
  const finishImpl = (err: any, final: boolean): void => {
    if (err !== undefined && err !== null && (error === undefined || error === null || error.code === "ERR_STREAM_PREMATURE_CLOSE")) error = err;
    if ((error === undefined || error === null) && !final) return;
    while (destroys.length > 0) (destroys.shift() as (err: any) => void)(error);
    if (final) {
      if (error === undefined || error === null) {
        while (lastCleanup.length > 0) (lastCleanup.shift() as () => void)();
      }
      __nextTick((): void => callback(error));
    }
  };
  const finish = (err?: any): void => {
    finishImpl(err, --finishCount === 0);
  };
  const onError = (err: any): void => {
    if (err !== undefined && err !== null && err.code !== "ERR_STREAM_PREMATURE_CLOSE") finish(err);
  };
  let ret: any = undefined;
  for (let i = 0; i < streams.length; i++) {
    const stream: Stream = streams[i];
    const reading = i < streams.length - 1;
    const writing = i > 0;
    const lastReadable = !reading && __isReadable(__rs(stream), __ws(stream)) === true;
    stream.on("error", onError);
    let done = false;
    stream.on("close", (): void => {
      done = true;
    });
    const eosCleanup = __eos(stream, reading, writing, (err?: any): void => {
      done = err === undefined || err === null;
    });
    if (lastReadable) {
      lastCleanup.push(eosCleanup);
      lastCleanup.push((): void => {
        stream.removeListener("error", onError);
      });
    }
    destroys.push((err: any): void => {
      if (done) return;
      done = true;
      stream.destroy(err !== undefined && err !== null ? err : __errDestroyed("pipe"));
    });
    if (i > 0) {
      finishCount += 2;
      const pipeCleanup = __pipeTo(ret, stream, finish);
      if (lastReadable) lastCleanup.push(pipeCleanup);
    }
    ret = stream;
  }
  return ret;
}

// the result detaches what watches `dst` finishing
function __pipeTo(src: Readable, dst: Stream, finish: (err?: any) => void): () => void {
  let ended = false;
  dst.on("close", (): void => {
    if (!ended) finish(__err("ERR_STREAM_PREMATURE_CLOSE"));
  });
  src.pipe(dst, { end: false });
  const endFn = (): void => {
    ended = true;
    (dst as any).end();
  };
  if (src._readableState.endEmitted) __nextTick(endFn);
  else src.once("end", endFn);
  const cleanup = __eos(dst, false, true, finish);
  __eos(src, true, false, (err?: any): void => {
    const rs = src._readableState;
    if (err !== undefined && err !== null && err.code === "ERR_STREAM_PREMATURE_CLOSE" && rs.ended && rs.errored === null && !rs.errorEmitted) {
      src.once("end", finish).once("error", finish);
    } else {
      finish(err);
    }
  });
  return cleanup;
}

function __pipelinePromise(...streams: any[]): Promise<void> {
  return new Promise<void>((resolve: () => void, reject: (e: any) => void): void => {
    pipeline(...streams, (err?: any): void => {
      if (err !== undefined && err !== null) reject(err);
      else resolve();
    });
  });
}

function __finishedPromise(stream: Stream, opts?: any): Promise<void> {
  return new Promise<void>((resolve: () => void, reject: (e: any) => void): void => {
    finished(stream, opts, (err?: any): void => {
      if (err !== undefined && err !== null) reject(err);
      else resolve();
    });
  });
}

export const promises = { pipeline: __pipelinePromise, finished: __finishedPromise };

export default Stream;
"#;

/// The source of the built-in `stream/promises` module.
pub(super) const PROMISES_SRC: &str = r#"import { promises as __p, finished as __finished } from "node:stream";

export function pipeline(...streams: any[]): Promise<void> {
  return __p.pipeline(...streams);
}

// a direct call: an `any` argument does not reach a class-typed
// parameter through an object member
export function finished(stream: any, opts?: any): Promise<void> {
  return new Promise<void>((resolve: () => void, reject: (e: any) => void): void => {
    __finished(stream, opts, (err?: any): void => {
      if (err !== undefined && err !== null) reject(err);
      else resolve();
    });
  });
}

export default __p;
"#;
