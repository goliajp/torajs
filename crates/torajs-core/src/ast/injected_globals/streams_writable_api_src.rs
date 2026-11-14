//! The public classes of the writable group (WHATWG Streams §5.2,
//! §5.3, §5.4): `$WSTREAM` is `WritableStream`, `$WWRITER`
//! `WritableStreamDefaultWriter`, `$WCTL`
//! `WritableStreamDefaultController`. Each holds its record of
//! [`super::streams_writable_src`] in a private field. A chunk is
//! `any`, as in the readable group. `$WS_SIGNAL_GET` is where the
//! controller's `signal` getter goes when the program has the abort
//! classes; without them the controller has no `signal`.

pub(super) const WRITABLE_SRC: &str = r#"
const __WSKey: symbol = Symbol("WritableStream");
class $WSTREAM<W = any> {
  #i: __WSStream;
  constructor(sink?: any, strategy?: any) {
    const st: any[] = __rs_strategy(strategy);
    if (sink !== undefined && (sink === null || (typeof sink !== "object" && typeof sink !== "function"))) {
      throw new TypeError("Failed to construct 'WritableStream': underlyingSink must be an object");
    }
    const has = sink !== undefined;
    const abort: any = has ? __rs_callable(sink, "abort", "underlyingSink") : undefined;
    const close: any = has ? __rs_callable(sink, "close", "underlyingSink") : undefined;
    const start: any = has ? __rs_callable(sink, "start", "underlyingSink") : undefined;
    const type: any = has ? sink.type : undefined;
    const write: any = has ? __rs_callable(sink, "write", "underlyingSink") : undefined;
    if (type !== undefined) {
      throw new RangeError("Invalid type is specified");
    }
    const s = new __WSStream();
    this.#i = s;
    s.size = st[1];
    s.hwm = __rs_hwm(st[0], 1);
    s.write = write;
    s.close = close;
    s.abort = abort;
    s.sink = sink;
    s.pub = new $WCTL(__WSKey, s);
    __ws_start(s, start);
  }
  get locked(): boolean {
    return this.#i.writer !== null;
  }
  abort(reason?: any): Promise<any> {
    const s = this.#i;
    if (s.writer !== null) {
      return Promise.reject(new TypeError("Cannot abort a locked WritableStream"));
    }
    return __ws_abort(s, reason);
  }
  close(): Promise<any> {
    const s = this.#i;
    if (s.writer !== null) {
      return Promise.reject(new TypeError("Cannot close a locked WritableStream"));
    }
    if (__ws_close_queued(s)) {
      return Promise.reject(new TypeError("Cannot close a WritableStream that is closing"));
    }
    return __ws_close(s);
  }
  getWriter(): $WWRITER {
    return new $WWRITER(this);
  }
  static {
    Object.defineProperty($WSTREAM.prototype, Symbol.toStringTag, { value: "WritableStream", configurable: true });
  }
  static __i(v: any): __WSStream {
    if (v === null || (typeof v !== "object" && typeof v !== "function") || !(#i in v)) {
      throw new TypeError("The argument is not a WritableStream");
    }
    return v.#i;
  }
}
class $WWRITER {
  #i: __WSWriter;
  constructor(stream: any) {
    const s = $WSTREAM.__i(stream);
    const w = new __WSWriter();
    this.#i = w;
    __ws_writer_init(w, s);
  }
  get closed(): Promise<any> {
    return this.#i.closed.promise;
  }
  get ready(): Promise<any> {
    return this.#i.ready.promise;
  }
  get desiredSize(): any {
    const s = this.#i.stream;
    if (s === null) {
      throw new TypeError("This writer has been released");
    }
    if (s.state === "errored" || s.state === "erroring") {
      return null;
    }
    if (s.state === "closed") {
      return 0;
    }
    return s.hwm - s.total;
  }
  abort(reason?: any): Promise<any> {
    const s = this.#i.stream;
    if (s === null) {
      return Promise.reject(new TypeError("This writer has been released"));
    }
    return __ws_abort(s, reason);
  }
  close(): Promise<any> {
    const s = this.#i.stream;
    if (s === null) {
      return Promise.reject(new TypeError("This writer has been released"));
    }
    if (__ws_close_queued(s)) {
      return Promise.reject(new TypeError("Cannot close a WritableStream that is closing"));
    }
    return __ws_close(s);
  }
  releaseLock(): void {
    const w = this.#i;
    const s = w.stream;
    if (s !== null) {
      __ws_release(w, s);
    }
  }
  write(chunk?: any): Promise<any> {
    const w = this.#i;
    const s = w.stream;
    if (s === null) {
      return Promise.reject(new TypeError("This writer has been released"));
    }
    return __ws_write(w, s, chunk);
  }
  static {
    Object.defineProperty($WWRITER.prototype, Symbol.toStringTag, { value: "WritableStreamDefaultWriter", configurable: true });
  }
}
class $WCTL {
  #i: __WSStream;
  constructor(key?: symbol, c?: any) {
    if (key !== __WSKey) {
      throw new TypeError("Illegal constructor");
    }
    this.#i = c;
  }
$WS_SIGNAL_GET  error(e?: any): void {
    const c = this.#i;
    if (c.state === "writable") {
      __ws_ctl_error(c, e);
    }
  }
  static {
    Object.defineProperty($WCTL.prototype, Symbol.toStringTag, { value: "WritableStreamDefaultController", configurable: true });
  }
}
"#;

/// The controller's `signal`, spliced at `$WS_SIGNAL_GET`.
pub(super) const WS_SIGNAL_GET_SRC: &str = r#"  get signal(): any {
    const s = this.#i;
    if (s.signal === undefined) {
      const sig = $S.__new();
      s.signal = sig;
      if (s.signalAborted) {
        $S.__signalAbort(sig, s.signalReason);
      }
    }
    return s.signal;
  }
"#;
