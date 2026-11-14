//! The TypeScript the program gets for `Event` and `EventTarget` (DOM
//! Standard §2.2, §2.7, §2.9); [`super::inject_event`] decides which
//! names each class is declared as. `$E` is the `Event` class, `$T`
//! the `EventTarget` class.
//!
//! There is no node tree, so an event's path is its target alone: a
//! dispatch runs the target's capture listeners, then (unless one of
//! them stopped propagation) its other listeners, both at
//! `AT_TARGET`, which is what §2.9 dispatch does for the path's only
//! item. A listener's exception is reported (printed to stderr) and
//! the dispatch goes on with the next listener.
//!
//! An event's state lives in private fields; the IDL attributes are
//! getters over them, except `isTrusted`, which is [LegacyUnforgeable]
//! and so the instance's own property (a data property here). The `signal` member of the listener options is
//! the `$SIGNAL_CHECK` / `$SIGNAL_FOLLOW` hooks (`$SIGNAL_LISTENING`
//! adds what the `AbortSignal` class asks of a target): an `AbortSignal` when
//! the program has that class, otherwise any value but `undefined` is
//! a TypeError, as no other value converts to an `AbortSignal`.
//!
//! [`CUSTOM_SRC`] is `CustomEvent` (§2.4), `$V` the class, declared only
//! for a program that reads the name.

pub(super) const EVENT_SRC: &str = r#"
class __EventListener {
  type: string;
  callback: any;
  capture: boolean;
  passive: boolean;
  once: boolean;
  removed: boolean;
  constructor(type: string, callback: any, capture: boolean, passive: boolean, once: boolean) {
    this.type = type;
    this.callback = callback;
    this.capture = capture;
    this.passive = passive;
    this.once = once;
    this.removed = false;
  }
}
class $E {
  static readonly NONE: number = 0;
  static readonly CAPTURING_PHASE: number = 1;
  static readonly AT_TARGET: number = 2;
  static readonly BUBBLING_PHASE: number = 3;
  #type: string;
  #bubbles: boolean;
  #cancelable: boolean;
  #composed: boolean;
  #target: $T | null = null;
  #current: $T | null = null;
  #phase: number = 0;
  #canceled: boolean = false;
  #stop: boolean = false;
  #stopNow: boolean = false;
  #passive: boolean = false;
  #dispatching: boolean = false;
  #timeStamp: number;
  isTrusted: boolean = false;
  constructor(type: string, init?: { bubbles?: boolean; cancelable?: boolean; composed?: boolean }) {
    this.#type = String(type);
    this.#bubbles = init !== undefined && init.bubbles === true;
    this.#cancelable = init !== undefined && init.cancelable === true;
    this.#composed = init !== undefined && init.composed === true;
    this.#timeStamp = performance.now();
  }
  get type(): string {
    return this.#type;
  }
  get target(): $T | null {
    return this.#target;
  }
  get srcElement(): $T | null {
    return this.#target;
  }
  get currentTarget(): $T | null {
    return this.#current;
  }
  composedPath(): $T[] {
    const t = this.#current;
    return t === null ? [] : [t];
  }
  get NONE(): number {
    return 0;
  }
  get CAPTURING_PHASE(): number {
    return 1;
  }
  get AT_TARGET(): number {
    return 2;
  }
  get BUBBLING_PHASE(): number {
    return 3;
  }
  get eventPhase(): number {
    return this.#phase;
  }
  stopPropagation(): void {
    this.#stop = true;
  }
  get cancelBubble(): boolean {
    return this.#stop;
  }
  set cancelBubble(value: boolean) {
    if (value) {
      this.#stop = true;
    }
  }
  stopImmediatePropagation(): void {
    this.#stop = true;
    this.#stopNow = true;
  }
  get bubbles(): boolean {
    return this.#bubbles;
  }
  get cancelable(): boolean {
    return this.#cancelable;
  }
  get returnValue(): boolean {
    return !this.#canceled;
  }
  set returnValue(value: boolean) {
    if (!value) {
      this.preventDefault();
    }
  }
  preventDefault(): void {
    if (this.#cancelable && !this.#passive) {
      this.#canceled = true;
    }
  }
  get defaultPrevented(): boolean {
    return this.#canceled;
  }
  get composed(): boolean {
    return this.#composed;
  }
  get timeStamp(): number {
    return this.#timeStamp;
  }
  initEvent(type: string, bubbles: boolean = false, cancelable: boolean = false): void {
    if (this.#dispatching) {
      return;
    }
    this.#type = String(type);
    this.#bubbles = bubbles;
    this.#cancelable = cancelable;
    this.#target = null;
    this.#canceled = false;
    this.#stop = false;
    this.#stopNow = false;
  }
  static {
    Object.defineProperty($E.prototype, Symbol.toStringTag, { value: "Event", configurable: true });
  }
  static __trusted(type: string): $E {
    const e = new $E(type);
    e.isTrusted = true;
    return e;
  }
  static __dispatch(event: $E, target: $T, listeners: __EventListener[]): boolean {
    if (event.#dispatching) {
      throw __DOMException_new("The event is already being dispatched.", "InvalidStateError");
    }
    event.#dispatching = true;
    event.#target = target;
    event.#phase = 2;
    $E.#invoke(event, target, listeners, true);
    $E.#invoke(event, target, listeners, false);
    event.#phase = 0;
    event.#current = null;
    event.#dispatching = false;
    event.#stop = false;
    event.#stopNow = false;
    return !event.#canceled;
  }
  static #invoke(event: $E, target: $T, all: __EventListener[], capturing: boolean): void {
    if (event.#stop) {
      return;
    }
    event.#current = target;
    const listeners = all.slice();
    for (let i = 0; i < listeners.length; i++) {
      const l = listeners[i];
      if (l.removed || l.type !== event.#type || l.capture !== capturing) {
        continue;
      }
      if (l.once) {
        $T.__remove(target, l);
      }
      event.#passive = l.passive;
      try {
        const cb: any = l.callback;
        if (typeof cb === "function") {
          cb.call(target, event);
        } else {
          const handle: any = cb.handleEvent;
          if (typeof handle !== "function") {
            throw new TypeError("The listener has no handleEvent method");
          }
          handle.call(cb, event);
        }
      } catch (e) {
        console.error("Uncaught " + String(e));
      }
      event.#passive = false;
      if (event.#stopNow) {
        break;
      }
    }
  }
}
class $T {
  #listeners: __EventListener[] = [];
  addEventListener(type: string, callback: any, options?: any): void {
    let capture = false;
    let passive = false;
    let once = false;
    let signal: any = undefined;
    if (options !== null && (typeof options === "object" || typeof options === "function")) {
      capture = !!options.capture;
      once = !!options.once;
      passive = !!options.passive;
      signal = options.signal;
    } else {
      capture = !!options;
    }
$SIGNAL_CHECK    if (callback === null || callback === undefined) {
      return;
    }
    const t = String(type);
    const list = this.#listeners;
    for (let i = 0; i < list.length; i++) {
      const l = list[i];
      if (l.type === t && l.callback === callback && l.capture === capture) {
        return;
      }
    }
    const l = new __EventListener(t, callback, capture, passive, once);
    list.push(l);
$SIGNAL_FOLLOW  }
  removeEventListener(type: string, callback: any, options?: any): void {
    let capture = false;
    if (options !== null && (typeof options === "object" || typeof options === "function")) {
      capture = !!options.capture;
    } else {
      capture = !!options;
    }
    const t = String(type);
    const list = this.#listeners;
    for (let i = 0; i < list.length; i++) {
      const l = list[i];
      if (l.type === t && l.callback === callback && l.capture === capture) {
        $T.__remove(this, l);
        return;
      }
    }
  }
  dispatchEvent(event: $E): boolean {
    return $E.__dispatch(event, this, this.#listeners);
  }
  static {
    Object.defineProperty($T.prototype, Symbol.toStringTag, { value: "EventTarget", configurable: true });
  }
$SIGNAL_LISTENING  static __remove(target: $T, l: __EventListener): void {
    l.removed = true;
    const list = target.#listeners;
    const i = list.indexOf(l);
    if (i >= 0) {
      list.splice(i, 1);
    }
  }
}
"#;

/// The `signal` member when the program has no `AbortSignal`.
pub(super) const NO_SIGNAL_CHECK: &str = r#"    if (signal !== undefined) {
      throw new TypeError("The \"options.signal\" property must be an instance of AbortSignal");
    }
"#;

/// The `signal` member when the program has the injected `AbortSignal`
/// (`$S`): §2.7 add an event listener steps 2 and 6.
pub(super) const SIGNAL_CHECK: &str = r#"    if (signal !== undefined) {
      if (!(signal instanceof $S)) {
        throw new TypeError("The \"options.signal\" property must be an instance of AbortSignal");
      }
      if (signal.aborted) {
        return;
      }
    }
"#;

/// Removes the listener `l` when the signal aborts.
pub(super) const SIGNAL_FOLLOW: &str = r#"    if (signal !== undefined) {
      const self = this;
      $S.__onAbort(signal, () => $T.__remove(self, l));
    }
"#;

/// Whether a target has a listener, for an `AbortSignal` to fire its
/// `abort` event only when something can see it.
pub(super) const SIGNAL_LISTENING: &str = r#"  static __listening(target: $T): boolean {
    return target.#listeners.length > 0;
  }
"#;

/// `CustomEvent` (DOM Standard §2.4): an `Event` (`$E`) carrying
/// `detail`. An event is being dispatched exactly while its phase is
/// not `NONE`, which is when `initCustomEvent` does nothing.
pub(super) const CUSTOM_SRC: &str = r#"
class $V extends $E {
  #detail: any = null;
  constructor(type: string, init?: { bubbles?: boolean; cancelable?: boolean; composed?: boolean; detail?: any }) {
    super(
      type,
      init === undefined
        ? undefined
        : { bubbles: init.bubbles, cancelable: init.cancelable, composed: init.composed },
    );
    if (init !== undefined && init.detail !== undefined) {
      this.#detail = init.detail;
    }
  }
  get detail(): any {
    return this.#detail;
  }
  initCustomEvent(type: string, bubbles: boolean = false, cancelable: boolean = false, detail: any = null): void {
    if (this.eventPhase !== 0) {
      return;
    }
    this.initEvent(type, bubbles, cancelable);
    this.#detail = detail;
  }
  static {
    Object.defineProperty($V.prototype, Symbol.toStringTag, { value: "CustomEvent", configurable: true });
  }
}
"#;
