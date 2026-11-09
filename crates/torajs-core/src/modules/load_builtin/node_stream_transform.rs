//! The `stream` module's source, part four: `Transform`, a `Duplex`
//! whose writes reach its readable side through `_transform` and
//! `_flush`, and `PassThrough`, which hands every chunk on unchanged.

pub(super) const SRC: &str = r#"
export class Transform extends Duplex {
  private __transformImpl: any = undefined;
  private __flushImpl: any = undefined;
  private __pending: ((err?: any) => void) | null = null;

  constructor(opts?: any) {
    super(opts);
    this._readableState.sync = false;
    if (opts !== undefined && opts !== null) {
      if (typeof opts.transform === "function") this.__transformImpl = opts.transform;
      if (typeof opts.flush === "function") this.__flushImpl = opts.flush;
    }
  }

  _transform(chunk: any, encoding: string, cb: (err?: any, data?: any) => void): void {
    const f = this.__transformImpl;
    if (f === undefined) throw __errNotImplemented("_transform()");
    Reflect.apply(f, this, [chunk, encoding, cb]);
  }

  _flush(cb: (err?: any, data?: any) => void): void {
    const f = this.__flushImpl;
    if (f === undefined) cb();
    else Reflect.apply(f, this, [cb]);
  }

  _final(cb: (err?: any) => void): void {
    if (!this._readableState.destroyed) {
      this._flush((er?: any, data?: any): void => {
        if (er !== undefined && er !== null) {
          cb(er);
          return;
        }
        if (data !== undefined && data !== null) this.push(data);
        this.push(null);
        cb();
      });
    } else {
      this.push(null);
      cb();
    }
  }

  _write(chunk: any, encoding: string, callback: (err?: any) => void): void {
    const rs = this._readableState;
    const ws = this._writableState;
    const length = rs.length;
    this._transform(chunk, encoding, (err?: any, val?: any): void => {
      if (err !== undefined && err !== null) {
        callback(err);
        return;
      }
      if (val !== undefined && val !== null) this.push(val);
      if (ws.ended || length === rs.length || rs.length < rs.highWaterMark) callback();
      else this.__pending = callback;
    });
  }

  _read(size: number): void {
    const cb = this.__pending;
    if (cb !== null) {
      this.__pending = null;
      cb();
    }
  }
}

export class PassThrough extends Transform {
  constructor(opts?: any) {
    super(opts);
  }
  _transform(chunk: any, encoding: string, cb: (err?: any, data?: any) => void): void {
    cb(null, chunk);
  }
}
"#;
