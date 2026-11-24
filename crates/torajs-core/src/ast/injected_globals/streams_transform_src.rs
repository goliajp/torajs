//! The TypeScript the program gets for a `TransformStream` with its
//! default controller (WHATWG Streams §6.2, §6.3, §6.4): the stream's
//! internal slots as a record and the abstract operations over it
//! ([`TRANSFORM_OPS_SRC`]), and the public classes `$TSTREAM`
//! (`TransformStream`) and `$TCTL` (`TransformStreamDefaultController`,
//! [`TRANSFORM_API_SRC`]). `$RSTREAM` and `$WSTREAM` are
//! the names the readable and writable classes are declared as.
//!
//! The two sides are a public `ReadableStream` and `WritableStream`
//! built over closures, the five algorithms of InitializeTransformStream.
//! Those algorithms answer a promise the controller must react to
//! directly: wrapping it in a new one, as a program's source or sink
//! result is, would settle every step two microtask turns late. So once
//! the two sides are built, their record's source and sink become
//! [`TS_DIRECT_DECL`]'s `__TS_DIRECT`, and the calls into a source or
//! sink spliced at `$TS_DIRECT*` ([`TS_DIRECT1_SRC`], [`TS_DIRECT0_SRC`],
//! [`TS_DIRECT_W_SRC`]) hand the closure's promise on as it is. The
//! closures never throw.

/// The source and sink of a transform stream's two sides: an object
/// only this group holds, so no program source or sink is ever taken
/// for it. Declared ahead of every operation that compares against it.
pub(super) const TS_DIRECT_DECL: &str = "\nconst __TS_DIRECT: any = {};\n";

/// Spliced at `$TS_DIRECT1` of `__rs_call`.
pub(super) const TS_DIRECT1_SRC: &str = "  if (self === __TS_DIRECT) {
    return Reflect.apply(f, self, [arg]);
  }
";

/// Spliced at `$TS_DIRECT0` of `__rs_call0`.
pub(super) const TS_DIRECT0_SRC: &str = "  if (self === __TS_DIRECT) {
    return Reflect.apply(f, self, []);
  }
";

/// Spliced at `$TS_DIRECT_W` of `__ws_process_write`, after its check
/// for a sink without `write`.
pub(super) const TS_DIRECT_W_SRC: &str = "  } else if (c.sink === __TS_DIRECT) {
    p = Reflect.apply(c.write, c.sink, [chunk, c.pub]);
";

/// The record and the operations, for every program with the transform
/// group, set-up streams included.
pub(super) const TRANSFORM_OPS_SRC: &str = r#"
const __TSKey: symbol = Symbol("TransformStream");
class __TSStream {
  backpressure: boolean = false;
  bpChange: __RSSlot | null = null;
  r: __RSStream;
  w: __WSStream;
  readable: $RSTREAM<any>;
  writable: $WSTREAM<any>;
  pub: any = undefined;
  t: any = undefined;
  transform: any = undefined;
  flush: any = undefined;
  cancel: any = undefined;
  finish: __RSSlot | null = null;
}
function __ts_init(s: __TSStream, start: Promise<any>, wh: number, wsize: any, rh: number, rsize: any): void {
  s.writable = new $WSTREAM(
    {
      start: (c: any): any => start,
      write: (chunk: any): any => __ts_sink_write(s, chunk),
      close: (): any => __ts_sink_close(s),
      abort: (reason: any): any => __ts_sink_abort(s, reason),
    },
    { highWaterMark: wh, size: wsize },
  );
  s.w = $WSTREAM.__i(s.writable);
  s.w.sink = __TS_DIRECT;
  s.readable = new $RSTREAM(
    {
      start: (c: any): any => start,
      pull: (c: any): any => __ts_source_pull(s),
      cancel: (reason: any): any => __ts_source_cancel(s, reason),
    },
    { highWaterMark: rh, size: rsize },
  );
  s.r = $RSTREAM.__i(s.readable);
  s.r.src = __TS_DIRECT;
  __ts_set_bp(s, true);
}
function __ts_set_bp(s: __TSStream, b: boolean): void {
  const p = s.bpChange;
  if (p !== null) {
    __rs_slot_resolve(p, undefined);
  }
  s.bpChange = new __RSSlot();
  s.backpressure = b;
}
function __ts_clear(s: __TSStream): void {
  s.transform = undefined;
  s.flush = undefined;
  s.cancel = undefined;
}
function __ts_unblock(s: __TSStream): void {
  if (s.backpressure) {
    __ts_set_bp(s, false);
  }
}
function __ts_error_writable_if_needed(s: __TSStream, e: any): void {
  if (s.w.state === "writable") {
    __ws_ctl_error(s.w, e);
  }
}
function __ts_error_writable(s: __TSStream, e: any): void {
  __ts_clear(s);
  __ts_error_writable_if_needed(s, e);
  __ts_unblock(s);
}
function __ts_error(s: __TSStream, e: any): void {
  __rs_ctl_error(s.r, e);
  __ts_error_writable(s, e);
}
function __ts_enqueue(s: __TSStream, chunk: any): void {
  const r = s.r;
  if (!__rs_can(r)) {
    throw new TypeError("The readable side is not in a state that permits enqueue");
  }
  try {
    __rs_ctl_enqueue(r, chunk);
  } catch (e) {
    __ts_error_writable(s, e);
    throw r.stored;
  }
  const bp = !__rs_should_pull(r);
  if (bp !== s.backpressure) {
    __ts_set_bp(s, true);
  }
}
function __ts_terminate(s: __TSStream): void {
  __rs_ctl_close(s.r);
  __ts_error_writable(s, new TypeError("TransformStream terminated"));
}
function __ts_transform(s: __TSStream, chunk: any): Promise<any> {
  let p: Promise<any>;
  const f: any = s.transform;
  if (f === undefined) {
    try {
      __ts_enqueue(s, chunk);
      p = __rs_resolved(undefined);
    } catch (e) {
      p = Promise.reject(e);
    }
  } else {
    try {
      p = __rs_resolved(Reflect.apply(f, s.t, [chunk, s.pub]));
    } catch (e) {
      p = Promise.reject(e);
    }
  }
  return p.catch((e: any): any => {
    __ts_error(s, e);
    throw e;
  });
}
function __ts_sink_write(s: __TSStream, chunk: any): Promise<any> {
  if (s.backpressure) {
    const p = s.bpChange as __RSSlot;
    return p.promise.then((v: any): any => {
      if (s.w.state === "erroring") {
        throw s.w.stored;
      }
      return __ts_transform(s, chunk);
    });
  }
  return __ts_transform(s, chunk);
}
function __ts_sink_abort(s: __TSStream, reason: any): Promise<any> {
  const done = s.finish;
  if (done !== null) {
    return done.promise;
  }
  const fin = new __RSSlot();
  s.finish = fin;
  const p: Promise<any> = __rs_call(s.cancel, s.t, reason);
  __ts_clear(s);
  p.then(
    (v: any): void => {
      if (s.r.state === "errored") {
        __rs_slot_reject(fin, s.r.stored);
      } else {
        __rs_ctl_error(s.r, reason);
        __rs_slot_resolve(fin, undefined);
      }
    },
    (e: any): void => {
      __rs_ctl_error(s.r, e);
      __rs_slot_reject(fin, e);
    },
  );
  return fin.promise;
}
function __ts_sink_close(s: __TSStream): Promise<any> {
  const done = s.finish;
  if (done !== null) {
    return done.promise;
  }
  const fin = new __RSSlot();
  s.finish = fin;
  const p: Promise<any> = __rs_call(s.flush, s.t, s.pub);
  __ts_clear(s);
  p.then(
    (v: any): void => {
      if (s.r.state === "errored") {
        __rs_slot_reject(fin, s.r.stored);
      } else {
        __rs_ctl_close(s.r);
        __rs_slot_resolve(fin, undefined);
      }
    },
    (e: any): void => {
      __rs_ctl_error(s.r, e);
      __rs_slot_reject(fin, e);
    },
  );
  return fin.promise;
}
function __ts_source_pull(s: __TSStream): Promise<any> {
  __ts_set_bp(s, false);
  const p = s.bpChange as __RSSlot;
  return p.promise;
}
function __ts_source_cancel(s: __TSStream, reason: any): Promise<any> {
  const done = s.finish;
  if (done !== null) {
    return done.promise;
  }
  const fin = new __RSSlot();
  s.finish = fin;
  const p: Promise<any> = __rs_call(s.cancel, s.t, reason);
  __ts_clear(s);
  p.then(
    (v: any): void => {
      if (s.w.state === "errored") {
        __rs_slot_reject(fin, s.w.stored);
      } else {
        __ts_error_writable_if_needed(s, reason);
        __ts_unblock(s);
        __rs_slot_resolve(fin, undefined);
      }
    },
    (e: any): void => {
      __ts_error_writable_if_needed(s, e);
      __ts_unblock(s);
      __rs_slot_reject(fin, e);
    },
  );
  return fin.promise;
}
"#;

/// The public classes, for a program that reads `TransformStream` or
/// its controller, or uses the global object as a value. A set-up
/// stream never hands its controller to a program, so without a read
/// of either name neither class is reachable.
pub(super) const TRANSFORM_API_SRC: &str = r#"
class $TSTREAM<I = any, O = any> {
  #i: __TSStream;
  constructor(transformer?: any, writableStrategy?: any, readableStrategy?: any) {
    if (transformer !== undefined && (transformer === null || (typeof transformer !== "object" && typeof transformer !== "function"))) {
      throw new TypeError("Failed to construct 'TransformStream': transformer must be an object");
    }
    const ws: any[] = __rs_strategy(writableStrategy);
    const rs: any[] = __rs_strategy(readableStrategy);
    const has = transformer !== undefined;
    const cancel: any = has ? __rs_callable(transformer, "cancel", "transformer") : undefined;
    const flush: any = has ? __rs_callable(transformer, "flush", "transformer") : undefined;
    const rtype: any = has ? transformer.readableType : undefined;
    const start: any = has ? __rs_callable(transformer, "start", "transformer") : undefined;
    const transform: any = has ? __rs_callable(transformer, "transform", "transformer") : undefined;
    const wtype: any = has ? transformer.writableType : undefined;
    if (rtype !== undefined) {
      throw new RangeError("Invalid readableType specified");
    }
    if (wtype !== undefined) {
      throw new RangeError("Invalid writableType specified");
    }
    const rh = __rs_hwm(rs[0], 0);
    const wh = __rs_hwm(ws[0], 1);
    const s = new __TSStream();
    this.#i = s;
    const started = new __RSSlot();
    __ts_init(s, started.promise, wh, ws[1], rh, rs[1]);
    s.t = transformer;
    s.transform = transform;
    s.flush = flush;
    s.cancel = cancel;
    s.pub = new $TCTL(__TSKey, s);
    let r: any = undefined;
    if (start !== undefined) {
      r = Reflect.apply(start, transformer, [s.pub]);
    }
    __rs_slot_resolve(started, r);
  }
  get readable(): $RSTREAM<any> {
    return this.#i.readable;
  }
  get writable(): $WSTREAM<any> {
    return this.#i.writable;
  }
  static {
    Object.defineProperty($TSTREAM.prototype, Symbol.toStringTag, { value: "TransformStream", configurable: true });
  }
}
class $TCTL {
  #i: __TSStream;
  constructor(key?: symbol, s?: any) {
    if (key !== __TSKey) {
      throw new TypeError("Illegal constructor");
    }
    this.#i = s;
  }
  get desiredSize(): any {
    return __rs_desired(this.#i.r);
  }
  enqueue(chunk?: any): void {
    __ts_enqueue(this.#i, chunk);
  }
  error(reason?: any): void {
    __ts_error(this.#i, reason);
  }
  terminate(): void {
    __ts_terminate(this.#i);
  }
  static {
    Object.defineProperty($TCTL.prototype, Symbol.toStringTag, { value: "TransformStreamDefaultController", configurable: true });
  }
}
"#;
