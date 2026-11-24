//! The public classes of the readable group (WHATWG Streams §4.2,
//! §4.4, §4.6): `$RSTREAM` is `ReadableStream`, `$RREADER`
//! `ReadableStreamDefaultReader`, `$RCTL`
//! `ReadableStreamDefaultController`. Each holds its record of
//! [`super::streams_readable_src`] in a private field, so a call on
//! another receiver is the TypeError the brand check answers.
//!
//! A chunk is `any`: the stream's type parameter only lets annotations
//! name a chunk type, and no chunk is stored in a slot of that type.
//! Byte streams (`type: "bytes"`) and BYOB readers are not supported
//! yet and throw a TypeError saying so. `$PIPE` is where the `pipeTo`
//! and `pipeThrough` methods go when the program gets them.

pub(super) const READABLE_SRC: &str = r#"
const __RSKey: symbol = Symbol("ReadableStream");
class $RSTREAM<R = any> {
  #i: __RSStream;
  constructor(source?: any, strategy?: any) {
    const st: any[] = __rs_strategy(strategy);
    if (source !== undefined && (source === null || (typeof source !== "object" && typeof source !== "function"))) {
      throw new TypeError("Failed to construct 'ReadableStream': underlyingSource must be an object");
    }
    const has = source !== undefined;
    const cancel: any = has ? __rs_callable(source, "cancel", "underlyingSource") : undefined;
    const pull: any = has ? __rs_callable(source, "pull", "underlyingSource") : undefined;
    const start: any = has ? __rs_callable(source, "start", "underlyingSource") : undefined;
    const type: any = has ? source.type : undefined;
    if (type !== undefined) {
      const t = String(type);
      if (t === "bytes") {
        throw new TypeError("ReadableStream with type \"bytes\" is not supported yet");
      }
      throw new TypeError("'" + t + "' is not a valid value for ReadableStreamType");
    }
    const s = new __RSStream();
    this.#i = s;
    s.size = st[1];
    s.hwm = __rs_hwm(st[0], 1);
    s.pull = pull;
    s.cancel = cancel;
    s.src = source;
    s.pub = new $RCTL(__RSKey, s);
    __rs_start(s, start);
  }
  get locked(): boolean {
    return this.#i.reader !== null;
  }
  cancel(reason?: any): Promise<any> {
    const s = this.#i;
    if (s.reader !== null) {
      return Promise.reject(new TypeError("Cannot cancel a locked ReadableStream"));
    }
    return __rs_cancel(s, reason);
  }
  getReader(options?: any): $RREADER {
    this.#i;
    const mode: any = __rs_dict(options, "options") ? options.mode : undefined;
    if (mode !== undefined) {
      const m = String(mode);
      if (m === "byob") {
        throw new TypeError("ReadableStream BYOB readers are not supported yet");
      }
      throw new TypeError("'" + m + "' is not a valid value for ReadableStreamReaderMode");
    }
    return new $RREADER(this);
  }
$PIPE  static {
    Object.defineProperty($RSTREAM.prototype, Symbol.toStringTag, { value: "ReadableStream", configurable: true });
  }
  static __i(v: any): __RSStream {
    if (v === null || (typeof v !== "object" && typeof v !== "function") || !(#i in v)) {
      throw new TypeError("The argument is not a ReadableStream");
    }
    return v.#i;
  }
}
class $RREADER {
  #i: __RSReader;
  constructor(stream: any) {
    const s = $RSTREAM.__i(stream);
    const r = new __RSReader();
    this.#i = r;
    __rs_reader_init(r, s);
  }
  get closed(): Promise<any> {
    return this.#i.closed;
  }
  read(): Promise<any> {
    const r = this.#i;
    const s = r.stream;
    if (s === null) {
      return Promise.reject(new TypeError("This reader has been released"));
    }
    const cap: any = Promise.withResolvers();
    const req = new __RSReadRequest(
      (v: any): void => {
        const f: any = cap.resolve;
        f({ value: v, done: false });
      },
      (): void => {
        const f: any = cap.resolve;
        f({ value: undefined, done: true });
      },
      (e: any): void => {
        const f: any = cap.reject;
        f(e);
      },
    );
    __rs_read(s, r, req);
    return cap.promise;
  }
  releaseLock(): void {
    const r = this.#i;
    const s = r.stream;
    if (s !== null) {
      __rs_release(r, s);
    }
  }
  cancel(reason?: any): Promise<any> {
    const s = this.#i.stream;
    if (s === null) {
      return Promise.reject(new TypeError("This reader has been released"));
    }
    return __rs_cancel(s, reason);
  }
  static {
    Object.defineProperty($RREADER.prototype, Symbol.toStringTag, { value: "ReadableStreamDefaultReader", configurable: true });
  }
}
class $RCTL {
  #i: __RSStream;
  constructor(key?: symbol, c?: any) {
    if (key !== __RSKey) {
      throw new TypeError("Illegal constructor");
    }
    this.#i = c;
  }
  get desiredSize(): any {
    return __rs_desired(this.#i);
  }
  close(): void {
    const c = this.#i;
    if (!__rs_can(c)) {
      throw new TypeError("The stream is not in a state that permits close");
    }
    __rs_ctl_close(c);
  }
  enqueue(chunk?: any): void {
    const c = this.#i;
    if (!__rs_can(c)) {
      throw new TypeError("The stream is not in a state that permits enqueue");
    }
    __rs_ctl_enqueue(c, chunk);
  }
  error(e?: any): void {
    __rs_ctl_error(this.#i, e);
  }
  static {
    Object.defineProperty($RCTL.prototype, Symbol.toStringTag, { value: "ReadableStreamDefaultController", configurable: true });
  }
}
"#;
