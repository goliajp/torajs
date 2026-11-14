//! Event subclasses of the WinterTC list beyond `CustomEvent`, each an
//! `Event` (`$E`) declared as `$V` only for a program that reads its
//! name: `ErrorEvent` (HTML §8.1.7.3) and `PromiseRejectionEvent`
//! (HTML §8.1.7.4). Their attributes return what they were initialized
//! to; an `unsigned long` member converts as WebIDL's ToUint32.

/// `ErrorEvent`; `error` reads `null` when the init has none, as bun
/// and the browsers answer.
pub(super) const ERROR_SRC: &str = r#"
class $V extends $E {
  #message: string = "";
  #filename: string = "";
  #lineno: number = 0;
  #colno: number = 0;
  #error: any = null;
  constructor(type: string, init?: { bubbles?: boolean; cancelable?: boolean; composed?: boolean; message?: string; filename?: string; lineno?: number; colno?: number; error?: any }) {
    super(
      type,
      init === undefined
        ? undefined
        : { bubbles: init.bubbles, cancelable: init.cancelable, composed: init.composed },
    );
    if (init !== undefined) {
      if (init.message !== undefined) {
        this.#message = String(init.message);
      }
      if (init.filename !== undefined) {
        this.#filename = String(init.filename);
      }
      if (init.lineno !== undefined) {
        this.#lineno = Number(init.lineno) >>> 0;
      }
      if (init.colno !== undefined) {
        this.#colno = Number(init.colno) >>> 0;
      }
      if (init.error !== undefined) {
        this.#error = init.error;
      }
    }
  }
  get message(): string {
    return this.#message;
  }
  get filename(): string {
    return this.#filename;
  }
  get lineno(): number {
    return this.#lineno;
  }
  get colno(): number {
    return this.#colno;
  }
  get error(): any {
    return this.#error;
  }
  static {
    Object.defineProperty($V.prototype, Symbol.toStringTag, { value: "ErrorEvent", configurable: true });
  }
}
"#;

/// `PromiseRejectionEvent`: the init dictionary and its `promise`
/// member are required, and `promise` is an `object`; either missing,
/// or a primitive `promise`, is a TypeError.
pub(super) const REJECTION_SRC: &str = r#"
class $V extends $E {
  #promise: any;
  #reason: any = undefined;
  constructor(type: string, init?: { bubbles?: boolean; cancelable?: boolean; composed?: boolean; promise?: any; reason?: any }) {
    if (init === undefined || init === null || init.promise === undefined) {
      throw new TypeError("Failed to construct 'PromiseRejectionEvent': required member promise is undefined.");
    }
    const p: any = init.promise;
    if (p === null || (typeof p !== "object" && typeof p !== "function")) {
      throw new TypeError("Failed to construct 'PromiseRejectionEvent': member promise is not an object.");
    }
    super(type, { bubbles: init.bubbles, cancelable: init.cancelable, composed: init.composed });
    this.#promise = p;
    this.#reason = init.reason;
  }
  get promise(): any {
    return this.#promise;
  }
  get reason(): any {
    return this.#reason;
  }
  static {
    Object.defineProperty($V.prototype, Symbol.toStringTag, { value: "PromiseRejectionEvent", configurable: true });
  }
}
"#;
