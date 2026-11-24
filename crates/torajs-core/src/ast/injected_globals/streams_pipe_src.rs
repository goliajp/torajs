//! `ReadableStream.prototype.pipeTo` (WHATWG Streams §4.2.5,
//! ReadableStreamPipeTo §4.9.1), following the reference
//! implementation's order of reactions: wait for the writer's ready
//! promise, read one chunk, write it without waiting; shutting down
//! waits for the last write before its action.
//!
//! [`PIPE_SRC`] is the method, spliced at `$PIPE` of the readable
//! group's source; it needs the writable group. A program that spells
//! `pipeTo` without the writable group gets [`PIPE_NONE_SRC`], which
//! rejects every destination, since no WritableStream can exist.
//! `pipeThrough` ([`PIPE_THROUGH_SRC`], [`PIPE_THROUGH_NONE_SRC`]) runs
//! on the same operations and comes the same way, for a program that
//! spells it. The
//! signal parts are spliced at `$PIPE_SIGNAL_*`: with the abort classes
//! a signal is checked and followed, without them a signal other than
//! `undefined` is a TypeError.

pub(super) const PIPE_SRC: &str = r#"  pipeTo(destination: any, options?: any): Promise<any> {
    try {
      const s = this.#i;
      const dest = $WSTREAM.__i(destination);
      const has = __rs_dict(options, "options");
      const pa = has ? !!options.preventAbort : false;
      const pcan = has ? !!options.preventCancel : false;
      const pc = has ? !!options.preventClose : false;
      const signal: any = has ? options.signal : undefined;
$PIPE_SIGNAL_CHECK      if (s.reader !== null) {
        throw new TypeError("Cannot pipe a locked ReadableStream");
      }
      if (dest.writer !== null) {
        throw new TypeError("Cannot pipe to a locked WritableStream");
      }
      return __rs_pipe(s, dest, pc, pa, pcan, signal);
    } catch (e) {
      return Promise.reject(e);
    }
  }
"#;

pub(super) const PIPE_NONE_SRC: &str = r#"  pipeTo(destination: any, options?: any): Promise<any> {
    return Promise.reject(new TypeError("The argument is not a WritableStream"));
  }
"#;

/// `ReadableStream.prototype.pipeThrough` (§4.2.4): the receiver is
/// checked first, then the pair's members are read and checked in
/// dictionary order (`readable`, `writable`), then the options as
/// `pipeTo` reads them, all before the locks.
pub(super) const PIPE_THROUGH_SRC: &str = r#"  pipeThrough(transform: any, options?: any): $RSTREAM<any> {
    const s = this.#i;
    const pair = __rs_dict(transform, "transform");
    const readable: any = pair ? transform.readable : undefined;
    $RSTREAM.__i(readable);
    const writable: any = pair ? transform.writable : undefined;
    const dest = $WSTREAM.__i(writable);
    const has = __rs_dict(options, "options");
    const pa = has ? !!options.preventAbort : false;
    const pcan = has ? !!options.preventCancel : false;
    const pc = has ? !!options.preventClose : false;
    const signal: any = has ? options.signal : undefined;
$PIPE_SIGNAL_CHECK    if (s.reader !== null) {
      throw new TypeError("Cannot pipe a locked ReadableStream");
    }
    if (dest.writer !== null) {
      throw new TypeError("Cannot pipe to a locked WritableStream");
    }
    __rs_handled(__rs_pipe(s, dest, pc, pa, pcan, signal));
    return readable;
  }
"#;

/// `pipeThrough` without the writable group: the receiver is checked,
/// the pair's `writable` is read, and no value of it can be a
/// WritableStream.
pub(super) const PIPE_THROUGH_NONE_SRC: &str = r#"  pipeThrough(transform: any, options?: any): $RSTREAM<any> {
    this.#i;
    const pair = __rs_dict(transform, "transform");
    $RSTREAM.__i(pair ? transform.readable : undefined);
    const writable: any = pair ? transform.writable : undefined;
    throw new TypeError("The argument is not a WritableStream");
  }
"#;

/// The signal check without the abort classes.
pub(super) const PIPE_NO_SIGNAL_CHECK: &str = r#"      if (signal !== undefined) {
        throw new TypeError("options.signal is not an AbortSignal");
      }
"#;

/// The signal check with the abort classes (`$S` is `AbortSignal`).
pub(super) const PIPE_SIGNAL_CHECK: &str = r#"      if (signal !== undefined && !(signal instanceof $S)) {
        throw new TypeError("options.signal is not an AbortSignal");
      }
"#;

/// Following the signal: its abort aborts the destination and cancels
/// the source (each unless prevented) once the pending writes are done,
/// then rejects the pipe with the reason. A signal aborted already
/// does so at once, before any read.
pub(super) const PIPE_SIGNAL_START: &str = r#"  if (signal !== undefined) {
    const alg = (): void => {
      const error: any = signal.reason;
      const all = (): Promise<any> => {
        const ps: Promise<any>[] = [];
        if (!pa) {
          ps.push(dest.state === "writable" ? __ws_abort(dest, error) : __rs_resolved(undefined));
        }
        if (!pcan) {
          ps.push(source.state === "readable" ? __rs_cancel(source, error) : __rs_resolved(undefined));
        }
        return Promise.all(ps);
      };
      __rs_pipe_shutdown_action(p, all, true, error);
    };
    p.abort = alg;
    if (signal.aborted) {
      alg();
      return p.done.promise;
    }
    $S.__onAbort(signal, alg);
  }
"#;

pub(super) const PIPE_SIGNAL_OFF: &str = r#"  if (p.signal !== undefined) {
    $S.__offAbort(p.signal, p.abort);
  }
"#;

pub(super) const PIPE_OPS_SRC: &str = r#"
class __RSPipe {
  source: __RSStream;
  dest: __WSStream;
  reader: __RSReader = new __RSReader();
  writer: __WSWriter = new __WSWriter();
  signal: any;
  abort: any = undefined;
  shuttingDown: boolean = false;
  current: Promise<any> = __rs_resolved(undefined);
  done: __RSSlot = new __RSSlot();
  constructor(source: __RSStream, dest: __WSStream, signal: any) {
    this.source = source;
    this.dest = dest;
    this.signal = signal;
  }
}
function __ws_close_propagate(s: __WSStream): Promise<any> {
  if (__ws_close_queued(s) || s.state === "closed") {
    return __rs_resolved(undefined);
  }
  if (s.state === "errored") {
    return Promise.reject(s.stored);
  }
  return __ws_close(s);
}
function __rs_pipe(source: __RSStream, dest: __WSStream, pc: boolean, pa: boolean, pcan: boolean, signal: any): Promise<any> {
  const p = new __RSPipe(source, dest, signal);
  __rs_reader_init(p.reader, source);
  __ws_writer_init(p.writer, dest);
  source.disturbed = true;
$PIPE_SIGNAL_START  if (source.state === "errored") {
    __rs_pipe_source_errored(p, pa, source.stored);
  } else {
    p.reader.closed.catch((e: any): void => {
      __rs_pipe_source_errored(p, pa, e);
    });
  }
  if (dest.state === "errored") {
    __rs_pipe_dest_errored(p, pcan, dest.stored);
  } else {
    p.writer.closed.promise.catch((e: any): void => {
      __rs_pipe_dest_errored(p, pcan, e);
    });
  }
  if (source.state === "closed") {
    __rs_pipe_source_closed(p, pc);
  } else {
    p.reader.closed.then((v: any): void => {
      __rs_pipe_source_closed(p, pc);
    }, __rs_noop);
  }
  if (__ws_close_queued(dest) || dest.state === "closed") {
    const closed = new TypeError("the destination writable stream closed before all data could be piped to it");
    if (!pcan) {
      __rs_pipe_shutdown_action(p, (): Promise<any> => __rs_cancel(source, closed), true, closed);
    } else {
      __rs_pipe_shutdown(p, true, closed);
    }
  }
  const loop = new __RSSlot();
  __rs_handled(loop.promise);
  __rs_pipe_next(p, loop, false);
  return p.done.promise;
}
function __rs_pipe_source_errored(p: __RSPipe, pa: boolean, e: any): void {
  if (!pa) {
    __rs_pipe_shutdown_action(p, (): Promise<any> => __ws_abort(p.dest, e), true, e);
  } else {
    __rs_pipe_shutdown(p, true, e);
  }
}
function __rs_pipe_dest_errored(p: __RSPipe, pcan: boolean, e: any): void {
  if (!pcan) {
    __rs_pipe_shutdown_action(p, (): Promise<any> => __rs_cancel(p.source, e), true, e);
  } else {
    __rs_pipe_shutdown(p, true, e);
  }
}
function __rs_pipe_source_closed(p: __RSPipe, pc: boolean): void {
  if (!pc) {
    __rs_pipe_shutdown_action(p, (): Promise<any> => __ws_close_propagate(p.dest), false, undefined);
  } else {
    __rs_pipe_shutdown(p, false, undefined);
  }
}
function __rs_pipe_next(p: __RSPipe, loop: __RSSlot, done: any): void {
  if (done) {
    __rs_slot_resolve(loop, undefined);
    return;
  }
  __rs_pipe_step(p).then(
    (d: any): void => {
      __rs_pipe_next(p, loop, d);
    },
    (e: any): void => {
      __rs_slot_reject(loop, e);
    },
  );
}
function __rs_pipe_step(p: __RSPipe): Promise<any> {
  if (p.shuttingDown) {
    return __rs_resolved(true);
  }
  return p.writer.ready.promise.then((v: any): Promise<any> => {
    const read = new __RSSlot();
    const req = new __RSReadRequest(
      (chunk: any): void => {
        p.current = __ws_write(p.writer, p.dest, chunk).catch(__rs_noop);
        __rs_slot_resolve(read, false);
      },
      (): void => {
        __rs_slot_resolve(read, true);
      },
      (e: any): void => {
        __rs_slot_reject(read, e);
      },
    );
    __rs_read(p.source, p.reader, req);
    return read.promise;
  });
}
function __rs_pipe_wait(p: __RSPipe): Promise<any> {
  const old = p.current;
  return old.then((v: any): any => (old !== p.current ? __rs_pipe_wait(p) : undefined));
}
function __rs_pipe_waits(p: __RSPipe): boolean {
  return p.dest.state === "writable" && !__ws_close_queued(p.dest);
}
function __rs_pipe_shutdown_action(p: __RSPipe, action: any, isErr: boolean, err: any): void {
  if (p.shuttingDown) {
    return;
  }
  p.shuttingDown = true;
  const rest = (v: any): void => {
    const f: any = action;
    const r: Promise<any> = f();
    r.then(
      (x: any): void => {
        __rs_pipe_finalize(p, isErr, err);
      },
      (e: any): void => {
        __rs_pipe_finalize(p, true, e);
      },
    );
  };
  if (__rs_pipe_waits(p)) {
    __rs_pipe_wait(p).then(rest, __rs_noop);
  } else {
    rest(undefined);
  }
}
function __rs_pipe_shutdown(p: __RSPipe, isErr: boolean, err: any): void {
  if (p.shuttingDown) {
    return;
  }
  p.shuttingDown = true;
  if (__rs_pipe_waits(p)) {
    __rs_pipe_wait(p).then((v: any): void => {
      __rs_pipe_finalize(p, isErr, err);
    }, __rs_noop);
  } else {
    __rs_pipe_finalize(p, isErr, err);
  }
}
function __rs_pipe_finalize(p: __RSPipe, isErr: boolean, err: any): void {
  __ws_release(p.writer, p.dest);
  __rs_release(p.reader, p.source);
$PIPE_SIGNAL_OFF  if (isErr) {
    __rs_slot_reject(p.done, err);
  } else {
    __rs_slot_resolve(p.done, undefined);
  }
}
"#;
