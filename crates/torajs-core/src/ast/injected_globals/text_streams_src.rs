//! The TypeScript the program gets for `TextEncoderStream` and
//! `TextDecoderStream` (WHATWG Encoding, the TextEncoderStream and
//! TextDecoderStream interfaces). Each sets up a transform stream with
//! its own transform and flush algorithms, through [`TS_SETUP_SRC`]'s
//! `__ts_setup` rather than the public `TransformStream` constructor:
//! setting up reads no transformer object and enqueues without the
//! controller's public `enqueue`, so a program that changes
//! `Object.prototype` or the controller's prototype observes neither.
//! `$RSTREAM` and `$WSTREAM` are the names the readable and writable
//! classes are declared as.

/// Spliced after the transform group. `$TS_SETUP_PUB` is
/// [`TS_SETUP_PUB_SRC`] when the program has the group's public classes
/// and empty otherwise: the algorithms ignore the controller, so
/// without the classes the record's `pub` stays `undefined`. The
/// algorithms have no `this`; a set-up stream's readable side has the
/// high-water mark 0 and its writable side 1, both counting each chunk
/// as 1.
pub(super) const TS_SETUP_SRC: &str = r#"
function __ts_setup(tf: (chunk: any, s: __TSStream) => void, fl: (s: __TSStream) => void): __TSStream {
  const s = new __TSStream();
  const started = new __RSSlot();
  __ts_init(s, started.promise, 1, undefined, 0, undefined);
  s.transform = (chunk: any, c: any): any => tf(chunk, s);
  s.flush = (c: any): any => fl(s);
$TS_SETUP_PUB  __rs_slot_resolve(started, undefined);
  return s;
}
"#;

/// A set-up stream's controller, with `$TCTL` the name the controller
/// class is declared as.
pub(super) const TS_SETUP_PUB_SRC: &str = "  s.pub = new $TCTL(__TSKey, s);\n";

/// `TextEncoderStream`, declared as `$TES`. A chunk converts to a
/// string; a lead surrogate at its end waits for the next chunk, which
/// may start with its trail, and one still waiting at the end encodes
/// as U+FFFD.
pub(super) const ENCODER_SRC: &str = r#"
class $TES {
  #encoding: string = "utf-8";
  #lead: number = -1;
  #t: __TSStream;
  constructor() {
    this.#t = __ts_setup(
      (chunk: any, t: __TSStream): void => {
        let s: string = `${chunk}`;
        if (this.#lead >= 0) {
          s = String.fromCharCode(this.#lead) + s;
          this.#lead = -1;
        }
        if (s.length > 0) {
          const last: number = s.charCodeAt(s.length - 1);
          if (last >= 0xd800 && last <= 0xdbff) {
            this.#lead = last;
            s = s.slice(0, -1);
          }
        }
        if (s !== "") {
          __ts_enqueue(t, __torajs_text_encode(s));
        }
      },
      (t: __TSStream): void => {
        if (this.#lead >= 0) {
          __ts_enqueue(t, new Uint8Array([0xef, 0xbf, 0xbd]));
        }
      },
    );
  }
  get encoding(): string {
    return this.#encoding;
  }
  get readable(): $RSTREAM<any> {
    return this.#t.readable;
  }
  get writable(): $WSTREAM<any> {
    return this.#t.writable;
  }
  static {
    for (const n of ["encoding", "readable", "writable"]) {
      Object.defineProperty($TES.prototype, n, { enumerable: true });
    }
    Object.defineProperty($TES.prototype, Symbol.toStringTag, {
      value: "TextEncoderStream",
      configurable: true,
    });
  }
}
"#;

/// The fields a `TextDecoderStream` keeps past a decoder's.
pub(super) const DECODER_FIELDS: &str = "  #t: __TSStream;\n";

/// The rest of `TextDecoderStream`, declared as `$TDS`, after its
/// constructor's label and option steps and its decode dispatch `dec`
/// (the decoder's, `text_codec::decoder_stream_body`). Each instance has
/// its own decoder state; a chunk decodes in streaming mode, and the
/// flush decodes what is left without it.
pub(super) const DECODER_TAIL_SRC: &str = r#"    const f: number = (this.#fatal ? 1 : 0) + (this.#ignoreBOM ? 2 : 0);
    this.#t = __ts_setup(
      (chunk: any, t: __TSStream): void => {
        // the kernel reads undefined as no input, which is no BufferSource here
        if (chunk === undefined) {
          throw new TypeError("The chunk is not an ArrayBuffer or an ArrayBufferView");
        }
        const s: string = dec(chunk, f + 4);
        if (s !== "") {
          __ts_enqueue(t, s);
        }
      },
      (t: __TSStream): void => {
        const s: string = dec(undefined, f);
        if (s !== "") {
          __ts_enqueue(t, s);
        }
      },
    );
  }
  get encoding(): string {
    return this.#encoding;
  }
  get fatal(): boolean {
    return this.#fatal;
  }
  get ignoreBOM(): boolean {
    return this.#ignoreBOM;
  }
  get readable(): $RSTREAM<any> {
    return this.#t.readable;
  }
  get writable(): $WSTREAM<any> {
    return this.#t.writable;
  }
  static {
    for (const n of ["encoding", "fatal", "ignoreBOM", "readable", "writable"]) {
      Object.defineProperty($TDS.prototype, n, { enumerable: true });
    }
    Object.defineProperty($TDS.prototype, Symbol.toStringTag, {
      value: "TextDecoderStream",
      configurable: true,
    });
  }
}
"#;
