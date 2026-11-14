//! The TypeScript the program gets for `MessageEvent` (HTML §9.2.1)
//! and for `MessagePort` and `MessageChannel` (HTML §9.4), spliced
//! after the `Event` / `EventTarget` source ([`super::event_src`]).
//! `$ME` is the `MessageEvent` class, `$MP` the `MessagePort` class,
//! `$MC` the `MessageChannel` class, `$E` / `$T` the event classes.
//!
//! A `MessageEvent`'s `ports` and `source` take only `MessagePort`s:
//! `$IS_PORT` is [`IS_PORT`] when the program has the port class, and
//! otherwise [`NO_PORT`], as then no value is one.
//!
//! Each end of a channel is a `__MessagePortEnd`: the port that owns
//! it (null once closed), the other end (null once either side
//! closed), and the port message queue. A transferred port hands its
//! end to a new port object and is left detached, as the transfer
//! steps of §9.4.4 do within one process. A message is copied with
//! the `structuredClone` walk when it is posted; each one queued on an
//! enabled end is one task of the immediate queue (`setImmediate`),
//! which keeps the process open until it ran; a message on an end not
//! started yet waits without one, so it does not keep the process
//! open. Delivery runs the task on whichever port owns the end then;
//! an end that is closed or disabled by then leaves it.

pub(super) const MESSAGE_EVENT_SRC: &str = r#"
$IS_PORT
class $ME extends $E {
  #data: any = null;
  #origin: string = "";
  #lastEventId: string = "";
  #source: any = null;
  #ports: any[] = [];
  constructor(type: string, init?: any) {
    if (arguments.length < 1) {
      throw new TypeError("Failed to construct 'MessageEvent': 1 argument required, but only 0 present.");
    }
    const has = init !== undefined && init !== null;
    if (has && typeof init !== "object" && typeof init !== "function") {
      throw new TypeError("Failed to construct 'MessageEvent': The provided value is not of type 'MessageEventInit'.");
    }
    super(type, has ? { bubbles: init.bubbles, cancelable: init.cancelable, composed: init.composed } : undefined);
    if (has) {
      const data: any = init.data;
      const lastEventId: any = init.lastEventId;
      const origin: any = init.origin;
      const ports: any = init.ports;
      const source: any = init.source;
      if (data !== undefined) {
        this.#data = data;
      }
      if (lastEventId !== undefined) {
        this.#lastEventId = String(lastEventId);
      }
      if (origin !== undefined) {
        this.#origin = String(origin);
      }
      if (ports !== undefined) {
        this.#ports = $ME.#portList(ports);
      }
      if (source !== undefined && source !== null) {
        if (!__MessageEvent_isPort(source)) {
          throw new TypeError("The source member is not of type 'MessagePort'.");
        }
        this.#source = source;
      }
    }
    Object.freeze(this.#ports);
  }
  get data(): any {
    return this.#data;
  }
  get origin(): string {
    return this.#origin;
  }
  get lastEventId(): string {
    return this.#lastEventId;
  }
  get source(): any {
    return this.#source;
  }
  get ports(): any[] {
    return this.#ports;
  }
  initMessageEvent(type: string, bubbles: boolean = false, cancelable: boolean = false, data: any = null, origin: string = "", lastEventId: string = "", source: any = null, ports: any = []): void {
    if (this.eventPhase !== 0) {
      return;
    }
    if (source !== null && !__MessageEvent_isPort(source)) {
      throw new TypeError("The source argument is not of type 'MessagePort'.");
    }
    const list = $ME.#portList(ports);
    Object.freeze(list);
    this.initEvent(type, bubbles, cancelable);
    this.#data = data;
    this.#origin = String(origin);
    this.#lastEventId = String(lastEventId);
    this.#source = source;
    this.#ports = list;
  }
  static {
    Object.defineProperty($ME.prototype, Symbol.toStringTag, { value: "MessageEvent", configurable: true });
  }
  // a sequence<MessagePort>
  static #portList(ports: any): any[] {
    if (ports === null || (typeof ports !== "object" && typeof ports !== "function") || typeof ports[Symbol.iterator] !== "function") {
      throw new TypeError("The ports member is not a sequence.");
    }
    const out: any[] = [];
    for (const p of ports) {
      if (!__MessageEvent_isPort(p)) {
        throw new TypeError("A ports entry is not of type 'MessagePort'.");
      }
      out.push(p);
    }
    return out;
  }
}
"#;

/// Whether a value is a port, when the program has the `MessagePort`
/// class (`$MP`).
pub(super) const IS_PORT: &str = r#"function __MessageEvent_isPort(p: any): boolean {
  return p instanceof $MP;
}"#;

/// The same when the program has no `MessagePort` class.
pub(super) const NO_PORT: &str = r#"function __MessageEvent_isPort(p: any): boolean {
  return false;
}"#;

/// `MessagePort` and `MessageChannel`. The port's constructor takes a
/// key only this source has, so a program's `new MessagePort()` is the
/// TypeError of the interface's missing constructor. `onmessage` and
/// `onmessageerror` are event handlers (HTML §8.1.8.1); setting
/// `onmessage` starts the port (§9.4.5). No message fails to
/// deserialize within one process, so `messageerror` is never fired.
pub(super) const PORT_SRC: &str = r#"
const __MessagePortKey: symbol = Symbol("MessagePort");
class __MessagePortEnd {
  port: $MP | null = null;
  peer: __MessagePortEnd | null = null;
  queue: any[] = [];
  enabled: boolean = false;
  // tasks of the immediate queue not run yet
  scheduled: number = 0;
}
class __MessagePortTask {
  data: any;
  ports: $MP[];
  constructor(data: any, ports: $MP[]) {
    this.data = data;
    this.ports = ports;
  }
}
class $MP extends $T {
  #end: __MessagePortEnd | null = null;
  #onmessage: any = null;
  #handler: any = null;
  #onmessageerror: any = null;
  #errorHandler: any = null;
  constructor(key?: symbol, end?: any) {
    super();
    if (key !== __MessagePortKey) {
      throw new TypeError("Illegal constructor");
    }
    if (end !== undefined && end !== null) {
      this.#end = end;
      end.port = this;
    }
  }
  postMessage(message: any, transfer: any = undefined): void {
    if (arguments.length < 1) {
      throw new TypeError("Failed to execute 'postMessage' on 'MessagePort': 1 argument required, but only 0 present.");
    }
    const list: any[] = $MP.#transferList(transfer);
    const end = this.#end;
    const target: __MessagePortEnd | null = end === null ? null : end.peer;
    for (let i = 0; i < list.length; i++) {
      if (list[i] === this) {
        throw __DOMException_new("Transfer list contains source port", "DataCloneError");
      }
    }
    // StructuredSerializeWithTransfer: each transferred object gets its
    // copy first, so the walk answers it wherever the message holds it
    const memo = new Map<any, any>();
    const ports: $MP[] = [];
    const fresh: $MP[] = [];
    const buffers: any[] = [];
    let doomed = false;
    for (let i = 0; i < list.length; i++) {
      const t: any = list[i];
      if (memo.has(t)) {
        throw __DOMException_new("Duplicate item in transfer list", "DataCloneError");
      }
      if (t instanceof $MP) {
        const port: $MP = t;
        const e = port.#end;
        if (e === null) {
          throw __DOMException_new("MessagePort in transfer list is already detached", "DataCloneError");
        }
        doomed = doomed || e === target;
        const n = new $MP(__MessagePortKey, null);
        memo.set(t, n);
        ports.push(t);
        fresh.push(n);
      } else if (t instanceof ArrayBuffer) {
        const b: any = t;
        if (b.detached || b.immutable) {
          __sc_fail();
        }
        memo.set(b, __sc_new_buffer(b));
        buffers.push(b);
      } else {
        __sc_fail();
      }
    }
    const data: any = __sc_value(message, memo);
    for (let i = 0; i < buffers.length; i++) {
      const b: any = buffers[i];
      __sc_bytes(b, memo.get(b));
      b.transfer();
    }
    for (let i = 0; i < ports.length; i++) {
      $MP.#hand(ports[i], fresh[i]);
    }
    // a message to a port it transfers is lost (§9.4.4 step 3)
    if (target === null || doomed) {
      return;
    }
    target.queue.push(new __MessagePortTask(data, fresh));
    if (target.enabled) {
      $MP.#schedule(target, 1);
    }
  }
  start(): void {
    const end = this.#end;
    if (end === null || end.enabled) {
      return;
    }
    end.enabled = true;
    $MP.#schedule(end, end.queue.length - end.scheduled);
  }
  close(): void {
    const end = this.#end;
    if (end === null) {
      return;
    }
    this.#end = null;
    end.port = null;
    end.enabled = false;
    end.queue = [];
    const peer = end.peer;
    if (peer !== null) {
      peer.peer = null;
      end.peer = null;
    }
  }
  get onmessage(): any {
    return this.#onmessage;
  }
  set onmessage(value: any) {
    const f = typeof value === "function" || (value !== null && typeof value === "object") ? value : null;
    if (f === null) {
      if (this.#handler !== null) {
        this.removeEventListener("message", this.#handler);
        this.#handler = null;
      }
    } else if (this.#handler === null) {
      const self = this;
      const handler = (e: $E): void => {
        const h: any = self.#onmessage;
        h.call(self, e);
      };
      this.#handler = handler;
      this.addEventListener("message", handler);
    }
    this.#onmessage = f;
    this.start();
  }
  get onmessageerror(): any {
    return this.#onmessageerror;
  }
  set onmessageerror(value: any) {
    const f = typeof value === "function" || (value !== null && typeof value === "object") ? value : null;
    if (f === null) {
      if (this.#errorHandler !== null) {
        this.removeEventListener("messageerror", this.#errorHandler);
        this.#errorHandler = null;
      }
    } else if (this.#errorHandler === null) {
      const self = this;
      const handler = (e: $E): void => {
        const h: any = self.#onmessageerror;
        h.call(self, e);
      };
      this.#errorHandler = handler;
      this.addEventListener("messageerror", handler);
    }
    this.#onmessageerror = f;
  }
  static {
    Object.defineProperty($MP.prototype, Symbol.toStringTag, { value: "MessagePort", configurable: true });
  }
  // the transfer argument: a sequence, or a StructuredSerializeOptions
  // dictionary whose transfer member is one
  static #transferList(transfer: any): any[] {
    const out: any[] = [];
    if (transfer === undefined || transfer === null) {
      return out;
    }
    if (typeof transfer !== "object" && typeof transfer !== "function") {
      throw new TypeError("The transfer argument is not an object.");
    }
    let list: any = transfer;
    if (typeof transfer[Symbol.iterator] !== "function") {
      list = transfer.transfer;
      if (list === undefined) {
        return out;
      }
      if (list === null || (typeof list !== "object" && typeof list !== "function") || typeof list[Symbol.iterator] !== "function") {
        throw new TypeError("The transfer member is not a sequence.");
      }
    }
    for (const t of list) {
      if (t === null || (typeof t !== "object" && typeof t !== "function")) {
        throw new TypeError("A transfer list entry is not an object.");
      }
      out.push(t);
    }
    return out;
  }
  // the transfer of `from` to the new port `to`, which is not started
  static #hand(from: $MP, to: $MP): void {
    const end = from.#end;
    from.#end = null;
    to.#end = end;
    if (end !== null) {
      end.port = to;
      end.enabled = false;
    }
  }
  static #schedule(end: __MessagePortEnd, n: number): void {
    for (let i = 0; i < n; i++) {
      end.scheduled++;
      setImmediate(() => $MP.#run(end));
    }
  }
  static #run(end: __MessagePortEnd): void {
    end.scheduled--;
    const port = end.port;
    if (port === null || !end.enabled || end.queue.length === 0) {
      return;
    }
    const task: __MessagePortTask = end.queue.shift();
    const event = new $ME("message", { data: task.data, ports: task.ports });
    event.isTrusted = true;
    port.dispatchEvent(event);
  }
}
class $MC {
  #port1: $MP;
  #port2: $MP;
  constructor() {
    const a = new __MessagePortEnd();
    const b = new __MessagePortEnd();
    a.peer = b;
    b.peer = a;
    this.#port1 = new $MP(__MessagePortKey, a);
    this.#port2 = new $MP(__MessagePortKey, b);
  }
  get port1(): $MP {
    return this.#port1;
  }
  get port2(): $MP {
    return this.#port2;
  }
  static {
    Object.defineProperty($MC.prototype, Symbol.toStringTag, { value: "MessageChannel", configurable: true });
  }
}
"#;
