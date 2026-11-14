//! The TypeScript the program gets for a `ReadableStream` with a
//! default controller (WHATWG Streams §4.9, §4.6, §4.7): the internal
//! slots of the stream, its controller and its default reader as
//! records the public classes ([`super::streams_readable_api_src`])
//! hold in a private field, and the abstract operations over them.
//!
//! A read request is a record of three steps (chunk, close, error), so
//! `pipeTo` reads through the same operation as `reader.read()`.

pub(super) const READABLE_OPS_SRC: &str = r#"
class __RSStream extends __RSQueue {
  state: string = "readable";
  reader: __RSReader | null = null;
  stored: any = undefined;
  disturbed: boolean = false;
  pub: any = undefined;
  started: boolean = false;
  closeRequested: boolean = false;
  pullAgain: boolean = false;
  pulling: boolean = false;
  hwm: number = 1;
  size: any = undefined;
  pull: any = undefined;
  cancel: any = undefined;
  src: any = undefined;
}
class __RSReadRequest {
  chunk: any;
  close: any;
  error: any;
  constructor(chunk: any, close: any, error: any) {
    this.chunk = chunk;
    this.close = close;
    this.error = error;
  }
}
class __RSReader {
  stream: __RSStream | null = null;
  requests: __RSReadRequest[] = [];
  closed: Promise<any>;
  closedRes: any = undefined;
  closedRej: any = undefined;
  constructor() {
    const cap: any = Promise.withResolvers();
    this.closed = cap.promise;
    this.closedRes = cap.resolve;
    this.closedRej = cap.reject;
  }
}
function __rs_close(s: __RSStream): void {
  s.state = "closed";
  const r = s.reader;
  if (r !== null) {
    const f: any = r.closedRes;
    f(undefined);
    const reqs = r.requests;
    r.requests = [];
    for (let i = 0; i < reqs.length; i++) {
      const g: any = reqs[i].close;
      g();
    }
  }
}
function __rs_error_requests(r: __RSReader, e: any): void {
  const reqs = r.requests;
  r.requests = [];
  for (let i = 0; i < reqs.length; i++) {
    const g: any = reqs[i].error;
    g(e);
  }
}
function __rs_error(s: __RSStream, e: any): void {
  s.state = "errored";
  s.stored = e;
  const r = s.reader;
  if (r !== null) {
    const f: any = r.closedRej;
    f(e);
    __rs_handled(r.closed);
    __rs_error_requests(r, e);
  }
}
function __rs_cancel(s: __RSStream, reason: any): Promise<any> {
  s.disturbed = true;
  if (s.state === "closed") {
    return __rs_resolved(undefined);
  }
  if (s.state === "errored") {
    return Promise.reject(s.stored);
  }
  __rs_close(s);
  __rs_reset(s);
  const p: Promise<any> = __rs_call(s.cancel, s.src, reason);
  __rs_clear(s);
  return p.then(__rs_undefined);
}
function __rs_can(c: __RSStream): boolean {
  return !c.closeRequested && c.state === "readable";
}
function __rs_desired(c: __RSStream): any {
  const st = c.state;
  if (st === "errored") {
    return null;
  }
  if (st === "closed") {
    return 0;
  }
  return c.hwm - c.total;
}
function __rs_clear(c: __RSStream): void {
  c.pull = undefined;
  c.cancel = undefined;
  c.size = undefined;
}
function __rs_should_pull(c: __RSStream): boolean {
  if (!__rs_can(c) || !c.started) {
    return false;
  }
  const r = c.reader;
  if (r !== null && r.requests.length > 0) {
    return true;
  }
  return c.hwm - c.total > 0;
}
function __rs_pull_if_needed(c: __RSStream): void {
  if (!__rs_should_pull(c)) {
    return;
  }
  if (c.pulling) {
    c.pullAgain = true;
    return;
  }
  c.pulling = true;
  __rs_call(c.pull, c.src, c.pub).then(
    (v: any): void => {
      c.pulling = false;
      if (c.pullAgain) {
        c.pullAgain = false;
        __rs_pull_if_needed(c);
      }
    },
    (e: any): void => {
      __rs_ctl_error(c, e);
    },
  );
}
function __rs_ctl_error(c: __RSStream, e: any): void {
  if (c.state !== "readable") {
    return;
  }
  __rs_reset(c);
  __rs_clear(c);
  __rs_error(c, e);
}
function __rs_ctl_close(c: __RSStream): void {
  if (!__rs_can(c)) {
    return;
  }
  c.closeRequested = true;
  if (c.queue.length === 0) {
    __rs_clear(c);
    __rs_close(c);
  }
}
function __rs_ctl_enqueue(c: __RSStream, chunk: any): void {
  if (!__rs_can(c)) {
    return;
  }
  const r = c.reader;
  if (r !== null && r.requests.length > 0) {
    const req = r.requests.shift() as __RSReadRequest;
    const f: any = req.chunk;
    f(chunk);
  } else {
    let size: number = 1;
    try {
      size = __rs_size(c.size, chunk);
    } catch (e) {
      __rs_ctl_error(c, e);
      throw e;
    }
    try {
      __rs_enqueue(c, chunk, size);
    } catch (e) {
      __rs_ctl_error(c, e);
      throw e;
    }
  }
  __rs_pull_if_needed(c);
}
function __rs_start(c: __RSStream, start: any): void {
  let r: any = undefined;
  if (start !== undefined) {
    r = Reflect.apply(start, c.src, [c.pub]);
  }
  __rs_resolved(r).then(
    (v: any): void => {
      c.started = true;
      __rs_pull_if_needed(c);
    },
    (e: any): void => {
      __rs_ctl_error(c, e);
    },
  );
}
function __rs_read(s: __RSStream, r: __RSReader, req: __RSReadRequest): void {
  s.disturbed = true;
  if (s.state === "closed") {
    const f: any = req.close;
    f();
  } else if (s.state === "errored") {
    const f: any = req.error;
    f(s.stored);
  } else {
    if (s.queue.length > 0) {
      const chunk: any = __rs_dequeue(s);
      if (s.closeRequested && s.queue.length === 0) {
        __rs_clear(s);
        __rs_close(s);
      } else {
        __rs_pull_if_needed(s);
      }
      const f: any = req.chunk;
      f(chunk);
    } else {
      r.requests.push(req);
      __rs_pull_if_needed(s);
    }
  }
}
function __rs_reader_init(r: __RSReader, s: __RSStream): void {
  if (s.reader !== null) {
    throw new TypeError("ReadableStream is locked");
  }
  r.stream = s;
  s.reader = r;
  if (s.state === "closed") {
    r.closed = __rs_resolved(undefined);
  } else if (s.state === "errored") {
    r.closed = Promise.reject(s.stored);
    __rs_handled(r.closed);
  }
}
function __rs_release(r: __RSReader, s: __RSStream): void {
  const e = new TypeError("Releasing reader");
  if (s.state === "readable") {
    const f: any = r.closedRej;
    f(e);
  } else {
    r.closed = Promise.reject(e);
  }
  __rs_handled(r.closed);
  s.reader = null;
  r.stream = null;
  __rs_error_requests(r, new TypeError("Releasing reader"));
}
"#;
