//! The source of the `internal/test_runner/mock` module, which only the
//! `test` module imports: `mock.fn`, `mock.method`, `restoreAll` and
//! `reset`, the `mock` a mock function carries, and the reset of a
//! test's mocks once it ends. A program that cannot read a tracker
//! links none of it (`ast::lower_builtin_wrapper_calls`). A mock function is
//! a function standing in for Node's proxy: its `name`, `length` and
//! `prototype` are its original's, copied when it is made, and it is a
//! constructor when its original is one.
//! Not provided: `getter`, `setter`, `property`, `timers` and `module`.

pub(super) const MOCK_SRC: &str = r#"// what a mock function remembers and does, as its `mock`
export class MockFunctionContext {
  __calls: any[] = [];
  __impl: any;
  __original: any;
  // the implementation for one call, by the call's index
  __once: Map<number, any> = new Map();
  // a mocked method's object, name and descriptor
  __object: any;
  __name: any;
  __descriptor: any;
  __times: any;
  constructor(impl: any, original: any, times: any) {
    this.__impl = impl;
    this.__original = original;
    this.__times = times;
  }
  get calls(): any[] {
    return this.__calls.slice();
  }
  callCount(): number {
    return this.__calls.length;
  }
  mockImplementation(fn: any): void {
    this.__impl = fn;
  }
  mockImplementationOnce(fn: any, onCall: any = undefined): void {
    this.__once.set(onCall === undefined ? this.__calls.length : onCall, fn);
  }
  resetCalls(): void {
    this.__calls = [];
  }
  // a mocked method's object gets its own property back; a mock
  // function goes back to its original
  restore(): void {
    if (this.__object !== undefined) Object.defineProperty(this.__object, this.__name, this.__descriptor);
    else this.__impl = this.__original;
  }
  __next(): any {
    const n = this.__calls.length;
    const once = this.__once.get(n);
    const impl = once === undefined ? this.__impl : once;
    // the call that uses up `times` still runs the mocked behavior
    if (n + 1 === this.__times) this.restore();
    this.__once.delete(n);
    return impl;
  }
}

// the mock stands in for Node's proxy: called, it runs the
// implementation on the receiver it is called on; under `new`, which
// it takes when its original is a constructor, it constructs through
// the implementation with the original's prototype and records the
// instance as both the call's `this` and its result; a function
// expression, which reads `new.target` where a nested declaration
// does not yet, bound without an annotation, which keeps its `this`
// tracked
function __mock_of(ctx: MockFunctionContext, original: any): any {
  const mock = function (this: any, ...args: any[]): any {
    const target = new.target;
    // the proxy's own check, before the call counts
    if (target !== undefined) Reflect.construct(Object, [], original);
    const impl = ctx.__next();
    let result: any = undefined;
    let error: any = undefined;
    try {
      result = target === undefined ? Reflect.apply(impl, this, args) : Reflect.construct(impl, args, target);
      return result;
    } catch (e) {
      error = e;
      throw e;
    } finally {
      ctx.__calls.push({
        arguments: args,
        error: error,
        result: result,
        stack: new Error(),
        target: target === undefined ? undefined : original,
        this: target === undefined ? this : result,
      });
    }
  };
  const f: any = mock;
  f.prototype = original.prototype;
  Object.defineProperty(f, "name", { value: original.name, configurable: true });
  Object.defineProperty(f, "length", { value: original.length, configurable: true });
  Object.defineProperty(f, "mock", { value: ctx, configurable: true });
  return f;
}

// what a mock made without an original stands in for, named as Node's is
function original(): void {}
const __default = original;

export class MockTracker {
  __mocks: MockFunctionContext[] = [];
  fn(original: any = undefined, implementation: any = undefined, options: any = undefined): any {
    if (original !== null && typeof original === "object") {
      options = original;
      original = undefined;
      implementation = undefined;
    } else if (implementation !== null && typeof implementation === "object") {
      options = implementation;
      implementation = undefined;
    }
    if (original === undefined) original = __default;
    if (implementation === undefined) implementation = original;
    const ctx = new MockFunctionContext(implementation, original, options?.times);
    this.__mocks.push(ctx);
    return __mock_of(ctx, original);
  }
  method(object: any, name: any, implementation: any = undefined, options: any = undefined): any {
    if (implementation !== null && typeof implementation === "object") {
      options = implementation;
      implementation = undefined;
    }
    let descriptor: any = undefined;
    for (let o = object; descriptor === undefined && o !== null; o = Object.getPrototypeOf(o))
      descriptor = Object.getOwnPropertyDescriptor(o, name);
    const original = descriptor === undefined ? undefined : descriptor.value;
    if (typeof original !== "function") throw new TypeError("The argument 'methodName' must be a method. Received " + String(original));
    const ctx = new MockFunctionContext(implementation === undefined ? original : implementation, original, options?.times);
    ctx.__object = object;
    ctx.__name = name;
    ctx.__descriptor = descriptor;
    this.__mocks.push(ctx);
    const mock = __mock_of(ctx, original);
    Object.defineProperty(object, name, {
      value: mock,
      writable: descriptor.writable,
      enumerable: descriptor.enumerable,
      configurable: descriptor.configurable,
    });
    return mock;
  }
  restoreAll(): void {
    for (const ctx of this.__mocks) ctx.restore();
  }
  reset(): void {
    this.restoreAll();
    this.__mocks = [];
  }
}

// a test's context's mocks, once the test ends
export function resetMocks(t: any): void {
  if (t.mocks !== undefined) t.mocks.reset();
}
"#;
