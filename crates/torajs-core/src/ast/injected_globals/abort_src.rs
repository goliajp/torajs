//! The TypeScript the program gets for `AbortSignal` and
//! `AbortController` (DOM Standard §3.1, §3.2), spliced after the
//! `Event` / `EventTarget` source ([`super::event_src`]). `$S` is the
//! `AbortSignal` class, `$C` the `AbortController` class, `$E` / `$T`
//! the event classes.
//!
//! The constructor of `AbortSignal` takes a key only this source has,
//! so a program's `new AbortSignal()` is the TypeError the interface's
//! missing constructor answers. `onabort` is an event handler (HTML
//! §8.1.8.1): its listener is added when the handler first becomes
//! non-null and removed when it becomes null again. The default abort
//! reason's message is bun's. `$ABORT_TIMEOUT` is where
//! [`ABORT_TIMEOUT_SRC`] goes when the program spells `timeout`.

pub(super) const ABORT_SRC: &str = r#"
const __AbortSignalKey: symbol = Symbol("AbortSignal");
const __AbortSignal_ran: (() => void)[] = [];
class $S extends $T {
  #aborted: boolean = false;
  #reason: any = undefined;
  #algorithms: (() => void)[] = [];
  #dependent: boolean = false;
  #sources: $S[] = [];
  #dependents: $S[] = [];
  #onabort: any = null;
  #handler: any = null;
  constructor(key?: symbol) {
    super();
    if (key !== __AbortSignalKey) {
      throw new TypeError("Illegal constructor");
    }
  }
  get aborted(): boolean {
    return this.#aborted;
  }
  get reason(): any {
    return this.#reason;
  }
  throwIfAborted(): void {
    if (this.#aborted) {
      throw this.#reason;
    }
  }
  get onabort(): any {
    return this.#onabort;
  }
  set onabort(value: any) {
    const f = typeof value === "function" || (value !== null && typeof value === "object") ? value : null;
    if (f === null) {
      if (this.#handler !== null) {
        this.removeEventListener("abort", this.#handler);
        this.#handler = null;
      }
    } else if (this.#handler === null) {
      const self = this;
      const handler = (e: $E): void => {
        const h: any = self.#onabort;
        h.call(self, e);
      };
      this.#handler = handler;
      this.addEventListener("abort", handler);
    }
    this.#onabort = f;
  }
  static {
    Object.defineProperty($S.prototype, Symbol.toStringTag, { value: "AbortSignal", configurable: true });
  }
  static abort(reason?: any): $S {
    const s = new $S(__AbortSignalKey);
    s.#aborted = true;
    s.#reason = reason === undefined ? $S.#defaultReason() : reason;
    return s;
  }
  static any(signals: $S[]): $S {
    const s = new $S(__AbortSignalKey);
    for (let i = 0; i < signals.length; i++) {
      const src = signals[i];
      if (src.#aborted) {
        s.#aborted = true;
        s.#reason = src.#reason;
        return s;
      }
    }
    s.#dependent = true;
    for (let i = 0; i < signals.length; i++) {
      const src = signals[i];
      if (!src.#dependent) {
        $S.#link(s, src);
      } else {
        for (let j = 0; j < src.#sources.length; j++) {
          $S.#link(s, src.#sources[j]);
        }
      }
    }
    return s;
  }
$ABORT_TIMEOUT  static #link(s: $S, src: $S): void {
    if (s.#sources.indexOf(src) < 0) {
      s.#sources.push(src);
      src.#dependents.push(s);
    }
  }
  static #defaultReason(): any {
    return __DOMException_new("The operation was aborted.", "AbortError");
  }
  static __new(): $S {
    return new $S(__AbortSignalKey);
  }
  static __onAbort(s: $S, f: () => void): void {
    if (!s.#aborted) {
      s.#algorithms.push(f);
    }
  }
  static __offAbort(s: $S, f: () => void): void {
    const i = s.#algorithms.indexOf(f);
    if (i >= 0) {
      s.#algorithms.splice(i, 1);
    }
  }
  static __signalAbort(s: $S, reason: any): void {
    if (s.#aborted) {
      return;
    }
    s.#aborted = true;
    s.#reason = reason === undefined ? $S.#defaultReason() : reason;
    if (s.#dependents.length === 0) {
      $S.#runSteps(s);
      return;
    }
    const deps: $S[] = [];
    for (let i = 0; i < s.#dependents.length; i++) {
      const d = s.#dependents[i];
      if (!d.#aborted) {
        d.#aborted = true;
        d.#reason = s.#reason;
        deps.push(d);
      }
    }
    $S.#runSteps(s);
    for (let i = 0; i < deps.length; i++) {
      $S.#runSteps(deps[i]);
    }
  }
  static #runSteps(s: $S): void {
    const algorithms = s.#algorithms;
    // an aborted signal takes no step, so all of them share one empty list
    s.#algorithms = __AbortSignal_ran;
    for (let i = 0; i < algorithms.length; i++) {
      algorithms[i]();
    }
    // an event no listener sees is not made
    if ($T.__listening(s)) {
      s.dispatchEvent($E.__trusted("abort"));
    }
  }
}
class $C {
  #signal: $S;
  constructor() {
    this.#signal = $S.__new();
  }
  get signal(): $S {
    return this.#signal;
  }
  abort(reason?: any): void {
    $S.__signalAbort(this.#signal, reason);
  }
  static {
    Object.defineProperty($C.prototype, Symbol.toStringTag, { value: "AbortController", configurable: true });
  }
}
"#;

/// `AbortSignal.timeout` (DOM §3.1.3): it arms an unref'd timer (one
/// that does not keep the process alive, as in node and bun); its
/// milliseconds argument converts as WebIDL's `[EnforceRange] unsigned
/// long long`, with bun's message. Spliced only into a program that
/// spells `timeout`, so the others link no timer for it.
pub(super) const ABORT_TIMEOUT_SRC: &str = r#"  static timeout(milliseconds: any): $S {
    const n: number = +milliseconds;
    const x: number = Math.trunc(n);
    if (!Number.isFinite(n) || x < 0 || x > 9007199254740991) {
      throw new TypeError("Value " + String(n) + " is outside the range [0, 9007199254740991]");
    }
    const s = new $S(__AbortSignalKey);
    const t: any = setTimeout(() => {
      $S.__signalAbort(s, __DOMException_new("The operation timed out.", "TimeoutError"));
    }, x);
    t.unref();
    return s;
  }
"#;
