//! The TypeScript the program gets for a `WritableStream` with a
//! default controller (WHATWG Streams §5.5, §5.6): the internal slots
//! of the stream, its controller and its default writer as records the
//! public classes ([`super::streams_writable_api_src`]) hold in a
//! private field, and the abstract operations over them. A promise the
//! spec keeps in a slot is a [`__RSSlot`], which knows whether it is
//! still pending. `$WS_ABORT_SIGNAL` is where signalling the
//! controller's abort signal goes when the program has the abort
//! classes, and `$TS_DIRECT_W` where a transform stream's writable side
//! calls its write algorithm without the wrapping promise, when the
//! program has the transform group.

pub(super) const WRITABLE_OPS_SRC: &str = r#"
const __ws_close_sentinel: symbol = Symbol("close");
class __WSAbortRequest {
  slot: __RSSlot = new __RSSlot();
  reason: any;
  was: boolean;
  constructor(reason: any, was: boolean) {
    this.reason = reason;
    this.was = was;
  }
}
class __WSStream extends __RSQueue {
  state: string = "writable";
  stored: any = undefined;
  writer: __WSWriter | null = null;
  backpressure: boolean = false;
  closeRequest: __RSSlot | null = null;
  inFlightWrite: __RSSlot | null = null;
  inFlightClose: __RSSlot | null = null;
  pendingAbort: __WSAbortRequest | null = null;
  writeRequests: __RSSlot[] = [];
  pub: any = undefined;
  signal: any = undefined;
  signalAborted: boolean = false;
  signalReason: any = undefined;
  started: boolean = false;
  hwm: number = 1;
  size: any = undefined;
  write: any = undefined;
  close: any = undefined;
  abort: any = undefined;
  sink: any = undefined;
}
class __WSWriter {
  stream: __WSStream | null = null;
  ready: __RSSlot = new __RSSlot();
  closed: __RSSlot = new __RSSlot();
}
function __ws_close_queued(s: __WSStream): boolean {
  return s.closeRequest !== null || s.inFlightClose !== null;
}
function __ws_in_flight(s: __WSStream): boolean {
  return s.inFlightWrite !== null || s.inFlightClose !== null;
}
function __ws_ready_rejected(w: __WSWriter, e: any): void {
  if (w.ready.pending) {
    __rs_slot_reject(w.ready, e);
    __rs_handled(w.ready.promise);
  } else {
    w.ready = __rs_slot_rejected(e);
  }
}
function __ws_closed_rejected(w: __WSWriter, e: any): void {
  if (w.closed.pending) {
    __rs_slot_reject(w.closed, e);
    __rs_handled(w.closed.promise);
  } else {
    w.closed = __rs_slot_rejected(e);
  }
}
function __ws_update_backpressure(s: __WSStream, bp: boolean): void {
  const w = s.writer;
  if (w !== null && bp !== s.backpressure) {
    if (bp) {
      w.ready = new __RSSlot();
    } else {
      __rs_slot_resolve(w.ready, undefined);
    }
  }
  s.backpressure = bp;
}
function __ws_abort(s: __WSStream, reason: any): Promise<any> {
  if (s.state === "closed" || s.state === "errored") {
    return __rs_resolved(undefined);
  }
$WS_ABORT_SIGNAL  const state = s.state;
  if (state === "closed" || state === "errored") {
    return __rs_resolved(undefined);
  }
  const pending = s.pendingAbort;
  if (pending !== null) {
    return pending.slot.promise;
  }
  const was = state === "erroring";
  const req = new __WSAbortRequest(was ? undefined : reason, was);
  s.pendingAbort = req;
  if (!was) {
    __ws_start_erroring(s, reason);
  }
  return req.slot.promise;
}
function __ws_close(s: __WSStream): Promise<any> {
  if (s.state === "closed" || s.state === "errored") {
    return Promise.reject(new TypeError("The stream is closed or errored"));
  }
  const p = new __RSSlot();
  s.closeRequest = p;
  const w = s.writer;
  if (w !== null && s.backpressure && s.state === "writable") {
    __rs_slot_resolve(w.ready, undefined);
  }
  __rs_enqueue(s, __ws_close_sentinel, 0);
  __ws_advance(s);
  return p.promise;
}
function __ws_deal_with_rejection(s: __WSStream, e: any): void {
  if (s.state === "writable") {
    __ws_start_erroring(s, e);
  } else {
    __ws_finish_erroring(s);
  }
}
function __ws_start_erroring(s: __WSStream, reason: any): void {
  s.state = "erroring";
  s.stored = reason;
  const w = s.writer;
  if (w !== null) {
    __ws_ready_rejected(w, reason);
  }
  if (!__ws_in_flight(s) && s.started) {
    __ws_finish_erroring(s);
  }
}
function __ws_finish_erroring(s: __WSStream): void {
  s.state = "errored";
  __rs_reset(s);
  const reqs = s.writeRequests;
  s.writeRequests = [];
  for (let i = 0; i < reqs.length; i++) {
    __rs_slot_reject(reqs[i], s.stored);
  }
  const req = s.pendingAbort;
  if (req === null) {
    __ws_reject_close(s);
    return;
  }
  s.pendingAbort = null;
  if (req.was) {
    __rs_slot_reject(req.slot, s.stored);
    __ws_reject_close(s);
    return;
  }
  const p: Promise<any> = __rs_call(s.abort, s.sink, req.reason);
  __ws_clear(s);
  p.then(
    (v: any): void => {
      __rs_slot_resolve(req.slot, undefined);
      __ws_reject_close(s);
    },
    (e: any): void => {
      __rs_slot_reject(req.slot, e);
      __ws_reject_close(s);
    },
  );
}
function __ws_reject_close(s: __WSStream): void {
  const p = s.closeRequest;
  if (p !== null) {
    __rs_slot_reject(p, s.stored);
    s.closeRequest = null;
  }
  const w = s.writer;
  if (w !== null) {
    __ws_closed_rejected(w, s.stored);
  }
}
function __ws_clear(c: __WSStream): void {
  c.write = undefined;
  c.close = undefined;
  c.abort = undefined;
  c.size = undefined;
}
function __ws_ctl_error(c: __WSStream, e: any): void {
  __ws_clear(c);
  __ws_start_erroring(c, e);
}
function __ws_backpressure(c: __WSStream): boolean {
  return c.hwm - c.total <= 0;
}
function __ws_advance(c: __WSStream): void {
  const s = c;
  if (!c.started || s.inFlightWrite !== null) {
    return;
  }
  if (s.state === "erroring") {
    __ws_finish_erroring(s);
    return;
  }
  if (c.queue.length === 0) {
    return;
  }
  const v: any = c.queue[0];
  if (v === __ws_close_sentinel) {
    __ws_process_close(c);
  } else {
    __ws_process_write(c, v);
  }
}
function __ws_process_close(c: __WSStream): void {
  const s = c;
  s.inFlightClose = s.closeRequest;
  s.closeRequest = null;
  __rs_dequeue(c);
  const p: Promise<any> = __rs_call0(c.close, c.sink);
  __ws_clear(c);
  p.then(
    (v: any): void => {
      __rs_slot_resolve(s.inFlightClose as __RSSlot, undefined);
      s.inFlightClose = null;
      if (s.state === "erroring") {
        s.stored = undefined;
        const req = s.pendingAbort;
        if (req !== null) {
          __rs_slot_resolve(req.slot, undefined);
          s.pendingAbort = null;
        }
      }
      s.state = "closed";
      const w = s.writer;
      if (w !== null) {
        __rs_slot_resolve(w.closed, undefined);
      }
    },
    (e: any): void => {
      __rs_slot_reject(s.inFlightClose as __RSSlot, e);
      s.inFlightClose = null;
      const req = s.pendingAbort;
      if (req !== null) {
        __rs_slot_reject(req.slot, e);
        s.pendingAbort = null;
      }
      __ws_deal_with_rejection(s, e);
    },
  );
}
function __ws_process_write(c: __WSStream, chunk: any): void {
  const s = c;
  s.inFlightWrite = s.writeRequests.shift() as __RSSlot;
  let p: Promise<any>;
  if (c.write === undefined) {
    p = __rs_resolved(undefined);
$TS_DIRECT_W  } else {
    try {
      p = __rs_resolved(Reflect.apply(c.write, c.sink, [chunk, c.pub]));
    } catch (e) {
      p = Promise.reject(e);
    }
  }
  p.then(
    (v: any): void => {
      __rs_slot_resolve(s.inFlightWrite as __RSSlot, undefined);
      s.inFlightWrite = null;
      __rs_dequeue(c);
      if (!__ws_close_queued(s) && s.state === "writable") {
        __ws_update_backpressure(s, __ws_backpressure(c));
      }
      __ws_advance(c);
    },
    (e: any): void => {
      if (s.state === "writable") {
        __ws_clear(c);
      }
      __rs_slot_reject(s.inFlightWrite as __RSSlot, e);
      s.inFlightWrite = null;
      __ws_deal_with_rejection(s, e);
    },
  );
}
function __ws_write(w: __WSWriter, s: __WSStream, chunk: any): Promise<any> {
  let size: number = 1;
  if (s.size !== undefined) {
    try {
      size = __rs_size(s.size, chunk);
    } catch (e) {
      if (s.state === "writable") {
        __ws_ctl_error(s, e);
      }
      size = 1;
    }
  }
  if (w.stream !== s) {
    return Promise.reject(new TypeError("This writer has been released"));
  }
  const state = s.state;
  if (state === "errored") {
    return Promise.reject(s.stored);
  }
  if (__ws_close_queued(s) || state === "closed") {
    return Promise.reject(new TypeError("The stream is closing or closed"));
  }
  if (state === "erroring") {
    return Promise.reject(s.stored);
  }
  const p = new __RSSlot();
  s.writeRequests.push(p);
  try {
    __rs_enqueue(s, chunk, size);
  } catch (e) {
    if (s.state === "writable") {
      __ws_ctl_error(s, e);
    }
    return p.promise;
  }
  if (!__ws_close_queued(s) && s.state === "writable") {
    __ws_update_backpressure(s, __ws_backpressure(s));
  }
  __ws_advance(s);
  return p.promise;
}
function __ws_writer_init(w: __WSWriter, s: __WSStream): void {
  if (s.writer !== null) {
    throw new TypeError("WritableStream is locked");
  }
  w.stream = s;
  s.writer = w;
  const state = s.state;
  if (state === "writable") {
    if (__ws_close_queued(s) || !s.backpressure) {
      w.ready = __rs_slot_resolved();
    }
  } else if (state === "erroring") {
    w.ready = __rs_slot_rejected(s.stored);
  } else if (state === "closed") {
    w.ready = __rs_slot_resolved();
    w.closed = __rs_slot_resolved();
  } else {
    w.ready = __rs_slot_rejected(s.stored);
    w.closed = __rs_slot_rejected(s.stored);
  }
}
function __ws_release(w: __WSWriter, s: __WSStream): void {
  const e = new TypeError("Releasing writer");
  __ws_ready_rejected(w, e);
  __ws_closed_rejected(w, e);
  s.writer = null;
  w.stream = null;
}
function __ws_start(c: __WSStream, start: any): void {
  __ws_update_backpressure(c, __ws_backpressure(c));
  let r: any = undefined;
  if (start !== undefined) {
    r = Reflect.apply(start, c.sink, [c.pub]);
  }
  __rs_resolved(r).then(
    (v: any): void => {
      c.started = true;
      __ws_advance(c);
    },
    (e: any): void => {
      c.started = true;
      __ws_deal_with_rejection(c, e);
    },
  );
}
"#;

/// Signalling the controller's abort signal (`$S` is `AbortSignal`),
/// spliced at `$WS_ABORT_SIGNAL`. The signal is made when the program
/// first reads it, so an abort before that is recorded for the getter.
pub(super) const WS_ABORT_SIGNAL_SRC: &str = r#"  if (!s.signalAborted) {
    s.signalAborted = true;
    s.signalReason = reason;
    if (s.signal !== undefined) {
      $S.__signalAbort(s.signal, reason);
    }
  }
"#;
