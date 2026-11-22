//! The TypeScript the program gets for `CompressionStream` (WHATWG
//! Compression). It sets up a transform stream through `__ts_setup`, as
//! the text streams do, over the torajs-flate-rt kernels
//! (`ssa_lower_call_class_synth::flate`). Each instance keeps its
//! encoder state in a private `Uint8Array` of `$SIZE` bytes, the
//! encoder's state size, which its reference count frees with the
//! stream. `$RSTREAM` and `$WSTREAM` are the names the readable and
//! writable classes are declared as.

/// `CompressionStream`, declared as `$CS`. The format converts with
/// ToString and must be one of the supported values of the
/// CompressionFormat enumeration; `"brotli"` is in the enumeration but
/// not supported, which the standard answers with the same TypeError.
/// A chunk the kernel refuses throws the pending TypeError out of the
/// transform, which errors the stream; an empty output is not enqueued.
pub(super) const COMPRESSION_SRC: &str = r#"
class $CS {
  #st: Uint8Array;
  #t: __TSStream;
  constructor(format: any) {
    const f: string = `${format}`;
    const n: number = f === "deflate" ? 0 : f === "deflate-raw" ? 1 : f === "gzip" ? 2 : -1;
    if (n < 0) {
      throw new TypeError(`Unsupported compression format: '${f}'`);
    }
    this.#st = new Uint8Array($SIZE);
    __torajs_flate_init(this.#st, 0, n);
    this.#t = __ts_setup(
      (chunk: any, t: __TSStream): void => {
        const out: any = __torajs_flate_deflate(this.#st, chunk, 0);
        if (out.length > 0) {
          __ts_enqueue(t, out);
        }
      },
      (t: __TSStream): void => {
        const out: any = __torajs_flate_deflate(this.#st, new Uint8Array(0), 1);
        if (out.length > 0) {
          __ts_enqueue(t, out);
        }
      },
    );
  }
  get readable(): $RSTREAM<any> {
    return this.#t.readable;
  }
  get writable(): $WSTREAM<any> {
    return this.#t.writable;
  }
  static {
    for (const n of ["readable", "writable"]) {
      Object.defineProperty($CS.prototype, n, { enumerable: true });
    }
    Object.defineProperty($CS.prototype, Symbol.toStringTag, {
      value: "CompressionStream",
      configurable: true,
    });
  }
}
"#;
