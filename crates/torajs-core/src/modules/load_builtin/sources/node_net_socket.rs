//! The source of the built-in `net` module, part two: `Socket` (see
//! [`super::node_net`] for what it answers to of Node's).

pub(super) const SRC: &str = r#"
export class Socket extends EventEmitter {
  connecting: boolean = false;
  pending: boolean = true;
  destroyed: boolean = false;
  readable: boolean = true;
  writable: boolean = true;
  allowHalfOpen: boolean = false;
  bytesRead: number = 0;
  bytesWritten: number = 0;
  // where a connect was asked to go, for its error
  __connHost: string = "";
  __connPort: number = 0;
  // the peer's address once read: it stays readable after the close
  __peer: AddressInfo | null = null;
  __id: number = -1;
  __server: Server | null = null;
  __flowing: boolean | null = null;
  // what arrived while not flowing, and whether the peer's end follows it
  __held: Buffer[] = [];
  __heldEnd: boolean = false;
  __ended: boolean = false;
  __endSent: boolean = false;
  __readEnded: boolean = false;
  // the kernels closed it while its end was still held (paused)
  __closeHeld: boolean = false;
  __needDrain: boolean = false;
  // write callbacks not called yet, in write order, each with
  // the count of bytes written once its own are
  __pending: ((err?: Error | null) => void)[] = [];
  __pendingAt: number[] = [];
  // the most bytes known to be with the kernel
  __inKernel: number = 0;
  __early: any[] = [];
  __encoding: string | null = null;
  __carry: Uint8Array | null = null;

  constructor(options?: any) {
    super();
    if (options !== undefined && options !== null && options.allowHalfOpen === true) this.allowHalfOpen = true;
  }

  // a `data` listener starts the flow unless the socket was paused
  on(type: EventName, listener: Listener): this {
    super.on(type, listener);
    if (type === "data" && this.__flowing === null) this.resume();
    return this;
  }

  addListener(type: EventName, listener: Listener): this {
    return this.on(type, listener);
  }

  prependListener(type: EventName, listener: Listener): this {
    super.prependListener(type, listener);
    if (type === "data" && this.__flowing === null) this.resume();
    return this;
  }

  prependOnceListener(type: EventName, listener: Listener): this {
    super.prependOnceListener(type, listener);
    if (type === "data" && this.__flowing === null) this.resume();
    return this;
  }

  connect(...args: any[]): this {
    let port: any = undefined;
    let host: any = undefined;
    let cb: any = undefined;
    if (args.length > 0 && typeof args[0] === "object" && args[0] !== null) {
      port = args[0].port;
      host = args[0].host;
      if (args[0].allowHalfOpen === true) this.allowHalfOpen = true;
      cb = args[1];
    } else {
      port = args[0];
      if (typeof args[1] === "function") cb = args[1];
      else {
        host = args[1];
        cb = args[2];
      }
    }
    if (typeof port === "string" && port !== "" && String(Number(port)) !== port) throw __notImplemented("connect() to an IPC path");
    const p = __port(port);
    const h: string = host === undefined || host === null ? "localhost" : String(host);
    if (typeof cb === "function") this.once("connect", cb);
    this.connecting = true;
    this.__connHost = __hostOf(h);
    this.__connPort = p;
    const id = __torajs_net_stream_connect(h, p);
    if (id === -1e6) throw __notImplemented("connect() to a host name (" + h + ")");
    if (id < 0) {
      const e = __sysError("connect", __torajs_net_code(-id), -id, this.__connHost, p);
      this.destroy(e);
      return this;
    }
    this.__id = id;
    __sockets.set(id, this);
    __pumpOn();
    const early = this.__early;
    this.__early = [];
    for (let i = 0; i < early.length; i += 3) this.write(early[i], early[i + 1], early[i + 2]);
    if (this.__ended) {
      this.__endSent = true;
      __torajs_net_stream_end(id);
    }
    return this;
  }

  // an accepted connection
  __adopt(id: number, server: Server): void {
    this.__id = id;
    this.__server = server;
    this.pending = false;
    __sockets.set(id, this);
  }

  __connected(): void {
    this.connecting = false;
    this.pending = false;
    this.emit("connect");
    this.emit("ready");
  }

  write(data: string | Uint8Array, encoding?: string | ((err?: Error | null) => void), cb?: (err?: Error | null) => void): boolean {
    const done = typeof encoding === "function" ? encoding : cb;
    const enc = typeof encoding === "string" ? encoding.toLowerCase() : "utf8";
    if (this.__ended || this.destroyed) {
      const e = this.destroyed
        ? new __NetError("Cannot call write after a stream was destroyed", "ERR_STREAM_DESTROYED")
        : new __NetError("write after end", "ERR_STREAM_WRITE_AFTER_END");
      __tick(() => {
        if (typeof done === "function") done(e);
        this.emit("error", e);
      });
      return false;
    }
    if (this.__id < 0) {
      this.__early.push(data, encoding, cb);
      return true;
    }
    let left = 0;
    if (typeof data === "string") {
      let flags = 0;
      if (enc === "latin1" || enc === "binary") flags = __LATIN1;
      else if (enc !== "utf8" && enc !== "utf-8") throw __notImplemented("write() in the '" + enc + "' encoding");
      left = __torajs_net_send(this.__id, data, flags);
      this.bytesWritten += flags === __LATIN1 ? data.length : __utf8Length(data);
    } else if (data instanceof Uint8Array) {
      const bytes: Uint8Array = data;
      left = __torajs_net_send_bytes(this.__id, bytes, 0);
      this.bytesWritten += bytes.length;
    } else {
      throw new TypeError("The \"chunk\" argument must be of type string or an instance of Buffer or Uint8Array");
    }
    // every callback queues so they run in write order (an earlier one
    // may wait on a drain still on its way); `left` 0 means all bytes so
    // far are with the kernel, and the tick settles up to this write only
    if (typeof done === "function") {
      this.__pending.push(done);
      this.__pendingAt.push(this.bytesWritten);
    }
    if (left === 0) {
      const at = this.bytesWritten;
      this.__inKernel = at;
      if (typeof done === "function") __tick(() => this.__settle(null, at));
    }
    if (left !== __GONE && left >= __HIGH_WATER) {
      this.__needDrain = true;
      return false;
    }
    return true;
  }

  // the socket has taken `taken` bytes, all that was queued when the
  // kernels saw its output empty
  __drained(taken: number): void {
    if (taken > this.__inKernel) this.__inKernel = taken;
    this.__settle(null, taken);
    if (!this.__needDrain) return;
    this.__needDrain = false;
    this.emit("drain");
  }

  // the FIN went, after everything written: `finish` comes on a tick,
  // after the callbacks of writes the socket took at once
  __finished(taken: number): void {
    if (taken > this.__inKernel) this.__inKernel = taken;
    __tick(() => {
      if (this.destroyed) return;
      this.__settle(null, taken);
      this.emit("finish");
    });
  }

  // call the write callbacks whose bytes are within `taken` (all of
  // them, with the error, for a socket that failed)
  __settle(err: Error | null, taken: number): void {
    const pending = this.__pending;
    const at = this.__pendingAt;
    let n = 0;
    while (n < pending.length && (err !== null || at[n] <= taken)) n++;
    if (n === 0) return;
    this.__pending = pending.slice(n);
    this.__pendingAt = at.slice(n);
    for (let i = 0; i < n; i++) pending[i](err);
  }

  end(data?: string | Uint8Array | (() => void), encoding?: string | (() => void), cb?: () => void): this {
    let done = cb;
    if (typeof data === "function") done = data;
    else {
      if (typeof encoding === "function") done = encoding;
      if (typeof data === "string" || data instanceof Uint8Array) {
        this.write(data, typeof encoding === "string" ? encoding : undefined);
      }
    }
    if (typeof done === "function") this.once("finish", done);
    if (this.__ended) return this;
    this.__ended = true;
    this.writable = false;
    // `finish` follows once the kernels report the FIN gone
    if (this.__id >= 0 && !this.destroyed) {
      this.__endSent = true;
      __torajs_net_stream_end(this.__id);
    }
    return this;
  }

  destroy(err?: Error): this {
    if (this.destroyed) return this;
    this.destroyed = true;
    this.readable = false;
    this.writable = false;
    if (this.__id >= 0 && __sockets.delete(this.__id)) __torajs_net_stream_destroy(this.__id);
    const e = err === undefined ? null : err;
    // after the caller returns, as Node's: writes already with the
    // kernel succeeded, the rest fail
    __tick(() => {
      if (this.__pending.length > 0) {
        this.__settle(null, this.__inKernel);
        this.__settle(new __NetError("Cannot call write after a stream was destroyed", "ERR_STREAM_DESTROYED"), 0);
      }
      this.__closed(e);
    });
    return this;
  }

  // the kernels report the socket gone: both sides ended, or failed.
  // It becomes destroyed on a tick, after a `finish` reported before,
  // and `close` (after `error`) follows, as Node's
  __gone(err: Error | null): void {
    // a clean close waits for the `end` the reader has not taken yet
    if (err === null && !this.__readEnded) {
      this.__closeHeld = true;
      return;
    }
    __tick(() => {
      if (this.destroyed) return;
      this.destroyed = true;
      this.readable = false;
      this.writable = false;
      if (this.__pending.length > 0) this.__settle(err, Infinity);
      this.__closed(err);
    });
  }

  __closed(err: Error | null): void {
    this.connecting = false;
    if (err !== null) this.emit("error", err);
    this.emit("close", err !== null);
    const server = this.__server;
    if (server !== null) server.__connGone();
  }

  setEncoding(encoding?: string): this {
    const enc = encoding === undefined || encoding === null ? "utf8" : String(encoding).toLowerCase();
    if (enc === "utf-8") this.__encoding = "utf8";
    else if (enc === "ucs2" || enc === "ucs-2" || enc === "utf-16le") this.__encoding = "utf16le";
    else if (enc === "binary") this.__encoding = "latin1";
    else this.__encoding = enc;
    return this;
  }

  pause(): this {
    this.__flowing = false;
    return this;
  }

  resume(): this {
    this.__flowing = true;
    const held = this.__held;
    this.__held = [];
    for (let i = 0; i < held.length; i++) {
      if (this.__flowing !== true) {
        // paused again by a listener: keep the rest
        for (let j = i; j < held.length; j++) this.__held.push(held[j]);
        return this;
      }
      this.__deliver(held[i]);
    }
    if (this.__heldEnd && this.__flowing === true) {
      this.__heldEnd = false;
      this.__readEnd();
    }
    return this;
  }

  isPaused(): boolean {
    return this.__flowing === false;
  }

  __arrived(chunk: Buffer): void {
    this.bytesRead += chunk.length;
    if (this.__flowing === true && this.__held.length === 0) this.__deliver(chunk);
    else this.__held.push(chunk);
  }

  // the peer ended its side: with nothing held and the socket not
  // paused, `end` comes now even if no one ever read it, as Node's
  __peerEnded(): void {
    if (this.__flowing !== false && this.__held.length === 0) this.__readEnd();
    else this.__heldEnd = true;
  }

  __readEnd(): void {
    if (this.__readEnded) return;
    this.__readEnded = true;
    this.readable = false;
    const rest = this.__decodeEnd();
    if (rest.length > 0) this.emit("data", rest);
    this.emit("end");
    if (!this.allowHalfOpen && !this.__ended) this.end();
    if (this.__closeHeld) {
      this.__closeHeld = false;
      this.__gone(null);
    }
  }

  __deliver(chunk: Buffer): void {
    const enc = this.__encoding;
    if (enc === null) {
      this.emit("data", chunk);
      return;
    }
    const s = this.__decode(chunk, enc);
    if (s.length > 0) this.emit("data", s);
  }

  // decode as Node's StringDecoder: a character (or a base64 group)
  // split between two reads is decoded once whole
  __decode(chunk: Uint8Array, enc: string): string {
    let bytes: Uint8Array = chunk;
    const carry = this.__carry;
    if (carry !== null) {
      const joined = new Uint8Array(carry.length + chunk.length);
      joined.set(carry, 0);
      joined.set(chunk, carry.length);
      bytes = joined;
      this.__carry = null;
    }
    const n = bytes.length;
    let tail = 0;
    if (enc === "utf8") tail = __utf8Tail(bytes);
    else if (enc === "base64" || enc === "base64url") tail = n % 3;
    else if (enc === "utf16le") {
      tail = n % 2;
      // a high surrogate waits for its pair
      if (tail === 0 && n >= 2 && bytes[n - 1] >= 0xd8 && bytes[n - 1] <= 0xdb) tail = 2;
    }
    const keep = n - tail;
    if (tail > 0) {
      const rest = new Uint8Array(tail);
      rest.set(bytes.subarray(keep), 0);
      this.__carry = rest;
    }
    const text = new Buffer(keep);
    text.set(bytes.subarray(0, keep), 0);
    return text.toString(enc);
  }

  // what the decoder still holds at the end: an incomplete UTF-8
  // sequence is one U+FFFD, a base64 rest its padded group
  __decodeEnd(): string {
    const carry = this.__carry;
    const enc = this.__encoding;
    if (carry === null || enc === null) return "";
    this.__carry = null;
    if (enc === "utf8") return "\ufffd";
    const b = new Buffer(carry.length);
    b.set(carry, 0);
    return b.toString(enc);
  }

  pipe(dest: any, options?: { end?: boolean }): any {
    const endDest = options === undefined || options === null || options.end !== false;
    this.on("data", (chunk: any) => {
      if (dest.write(chunk) === false) {
        this.pause();
        dest.once("drain", () => {
          this.resume();
        });
      }
    });
    if (endDest) {
      this.on("end", () => {
        dest.end();
      });
    }
    return dest;
  }

  address(): AddressInfo | {} {
    const a = __addressOf(this.__id, 0);
    return a === null ? {} : a;
  }

  __peerInfo(): AddressInfo | null {
    if (this.__peer === null && !this.connecting && !this.destroyed) this.__peer = __addressOf(this.__id, 1);
    return this.__peer;
  }

  get remoteAddress(): string | undefined {
    const a = this.__peerInfo();
    return a === null ? undefined : a.address;
  }

  get remotePort(): number | undefined {
    const a = this.__peerInfo();
    return a === null ? undefined : a.port;
  }

  get remoteFamily(): string | undefined {
    const a = this.__peerInfo();
    return a === null ? undefined : a.family;
  }

  get localAddress(): string | undefined {
    const a = __addressOf(this.__id, 0);
    return a === null ? undefined : a.address;
  }

  get localPort(): number | undefined {
    const a = __addressOf(this.__id, 0);
    return a === null ? undefined : a.port;
  }

  get localFamily(): string | undefined {
    const a = __addressOf(this.__id, 0);
    return a === null ? undefined : a.family;
  }

  setNoDelay(noDelay?: boolean): this {
    return this;
  }

  setKeepAlive(enable?: boolean, delay?: number): this {
    return this;
  }

  setTimeout(ms: number, cb?: () => void): this {
    throw __notImplemented("setTimeout()");
  }

  ref(): this {
    throw __notImplemented("ref()");
  }

  unref(): this {
    throw __notImplemented("unref()");
  }
}
"#;
