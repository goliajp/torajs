//! `ReadableStream.prototype.pipeThrough`, with and without the
//! writable group; both run on the operations of `pipeTo`.

/// `ReadableStream.prototype.pipeThrough` (§4.2.4): the receiver is
/// checked first, then the pair's members are read and checked in
/// dictionary order (`readable`, `writable`), then the options as
/// `pipeTo` reads them, all before the locks.
pub(in crate::ast::injected_globals) const PIPE_THROUGH_SRC: &str = r#"  pipeThrough(transform: any, options?: any): $RSTREAM<any> {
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
pub(in crate::ast::injected_globals) const PIPE_THROUGH_NONE_SRC: &str = r#"  pipeThrough(transform: any, options?: any): $RSTREAM<any> {
    this.#i;
    const pair = __rs_dict(transform, "transform");
    $RSTREAM.__i(pair ? transform.readable : undefined);
    const writable: any = pair ? transform.writable : undefined;
    throw new TypeError("The argument is not a WritableStream");
  }
"#;
