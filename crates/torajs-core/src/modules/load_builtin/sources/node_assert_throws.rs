//! The `assert` module's source, part four: `throws` / `doesNotThrow`
//! and their promise forms `rejects` / `doesNotReject`, with the
//! expected error given as a class, a RegExp, a validation function or
//! a validation object.

pub(super) const SRC: &str = r#"
// what a block threw, or this marker when it returned
class __NoException {}
const __none = new __NoException();

function __caught(block: () => unknown): unknown {
  try {
    block();
  } catch (e) {
    return e;
  }
  return __none;
}

function __is_thenable(v: any): boolean {
  return v instanceof Promise || (v !== null && typeof v === "object" && typeof v.then === "function");
}

async function __rejection(promiseFn: any): Promise<unknown> {
  let p: any = promiseFn;
  if (typeof promiseFn === "function") {
    p = promiseFn();
    if (!__is_thenable(p))
      throw new __CodedTypeError(
        'Expected instance of Promise to be returned from the "promiseFn" function but got ' +
          __type_text(p) +
          ".",
        "ERR_INVALID_RETURN_VALUE",
      );
  } else if (!__is_thenable(promiseFn)) {
    throw new __CodedTypeError(
      'The "promiseFn" argument must be of type function or an instance of Promise.' + __received(promiseFn),
      "ERR_INVALID_ARG_TYPE",
    );
  }
  try {
    await p;
  } catch (e) {
    return e;
  }
  return __none;
}

function __details(message: AssertMessage | undefined): string {
  return message === undefined ? "." : ": " + String(message instanceof Error ? message.message : message);
}

// the two sides of a validation object mismatch, as Node names them
class Comparison {}

// whether `key` names a property of `v`, own or inherited
function __has(v: any, key: string): boolean {
  return v[key] !== undefined || key in v;
}

// one key of a validation object against the thrown value
function __check_key(
  actual: any,
  expected: any,
  key: string,
  message: AssertMessage | undefined,
  operator: string,
): void {
  if (__has(actual, key) && __deep_equal(actual[key], expected[key], true)) return;
  if (message instanceof Error) throw message;
  if (message !== undefined) throw __failure_text(actual, expected, message, operator, false);
  const shownActual: any = new Comparison();
  const shownExpected: any = new Comparison();
  const keys = Object.keys(expected);
  if (expected instanceof Error) keys.push("name", "message");
  for (const k of keys) {
    if (__has(actual, k) && shownActual[k] === undefined) shownActual[k] = actual[k];
    if (shownExpected[k] === undefined) shownExpected[k] = expected[k];
  }
  const err = new AssertionError({ actual: shownActual, expected: shownExpected, operator: "deepStrictEqual" });
  err.actual = actual;
  err.expected = expected;
  err.operator = operator;
  throw err;
}

// whether `actual` is the exception `expected` describes; a mismatch
// throws the assertion error
function __expect(actual: any, expected: any, message: AssertMessage | undefined, operator: string): void {
  let text = "";
  if (typeof expected !== "function") {
    if (expected instanceof RegExp) {
      const str = String(actual);
      if (expected.exec(str) !== null) return;
      text =
        "The input did not match the regular expression " +
        __inspect(expected, false) +
        ". Input:\n\n" +
        __inspect(str, false) +
        "\n";
    } else if (typeof actual !== "object" || actual === null) {
      const err = __failure(actual, expected, message, "deepStrictEqual");
      if (err instanceof AssertionError) err.operator = operator;
      throw err;
    } else {
      const keys = Object.keys(expected);
      if (expected instanceof Error) keys.push("name", "message");
      else if (keys.length === 0)
        throw new __CodedTypeError(
          "The argument 'error' may not be an empty object. Received {}",
          "ERR_INVALID_ARG_VALUE",
        );
      for (const key of keys) {
        if (
          typeof actual[key] === "string" &&
          expected[key] instanceof RegExp &&
          expected[key].exec(actual[key]) !== null
        )
          continue;
        __check_key(actual, expected, key, message, operator);
      }
      return;
    }
  } else if (expected.prototype !== undefined && actual instanceof expected) {
    return;
  } else if (expected.prototype instanceof Error) {
    if (actual instanceof Error) {
      text =
        'The error is expected to be an instance of "' +
        expected.name +
        '". Received "' +
        actual.constructor.name +
        '"';
      if (actual.message) text += "\n\nError message:\n\n" + actual.message;
    } else {
      text =
        'The error is expected to be an instance of "' +
        expected.name +
        '". Received "' +
        __inspect(actual, false) +
        '"';
    }
  } else {
    const res = expected.call({}, actual);
    if (res === true) return;
    const name: string = expected.name;
    text =
      "The " +
      (name.length > 0 ? '"' + name + '" ' : "") +
      'validation function is expected to return "true". Received ' +
      __inspect(res, false);
    if (actual instanceof Error) text += "\n\nCaught error:\n\n" + String(actual);
  }
  if (message instanceof Error) throw message;
  if (message !== undefined) throw __failure_text(actual, expected, message, operator, false);
  throw __failure_text(actual, expected, text, operator, true);
}

function __expects(
  actual: unknown,
  error: unknown,
  message: AssertMessage | undefined,
  kind: string,
  operator: string,
): void {
  let expected: any = error;
  let msg = message;
  if (typeof expected === "string") {
    msg = expected;
    expected = undefined;
  }
  if (actual === __none) {
    let details = "";
    if (
      expected !== undefined &&
      expected !== null &&
      typeof expected.name === "string" &&
      expected.name.length > 0
    )
      details = " (" + expected.name + ")";
    details += __details(msg);
    throw __failure_text(undefined, expected, "Missing expected " + kind + details, operator, false);
  }
  if (expected === undefined || expected === null) return;
  __expect(actual, expected, msg, operator);
}

function __has_matching(actual: any, expected: any): boolean {
  if (expected instanceof RegExp) return expected.exec(String(actual)) !== null;
  if (typeof expected !== "function")
    throw new __CodedTypeError(
      'The "expected" argument must be of type function or an instance of RegExp.' + __received(expected),
      "ERR_INVALID_ARG_TYPE",
    );
  if (expected.prototype !== undefined && actual instanceof expected) return true;
  if (expected.prototype instanceof Error) return false;
  return expected.call({}, actual) === true;
}

function __expects_none(
  actual: unknown,
  error: unknown,
  message: AssertMessage | undefined,
  kind: string,
  operator: string,
): void {
  if (actual === __none) return;
  let expected: any = error;
  let msg = message;
  if (typeof expected === "string") {
    msg = expected;
    expected = undefined;
  }
  if (expected === undefined || __has_matching(actual, expected)) {
    const thrown: any = actual;
    const shown = thrown !== null && thrown !== undefined ? thrown.message : undefined;
    throw __failure_text(
      actual,
      expected,
      "Got unwanted " + kind + __details(msg) + '\nActual message: "' + shown + '"',
      operator,
      false,
    );
  }
  throw actual;
}

export function throws(block: () => unknown, message?: AssertMessage): void;
export function throws(block: () => unknown, error: AssertPredicate, message?: AssertMessage): void;
export function throws(block: () => unknown, error?: unknown, message?: AssertMessage): void {
  __expects(__caught(block), error, message, "exception", "throws");
}

export function doesNotThrow(block: () => unknown, message?: AssertMessage): void;
export function doesNotThrow(block: () => unknown, error: AssertPredicate, message?: AssertMessage): void;
export function doesNotThrow(block: () => unknown, error?: unknown, message?: AssertMessage): void {
  __expects_none(__caught(block), error, message, "exception", "doesNotThrow");
}

export function rejects(
  block: (() => Promise<unknown>) | Promise<unknown>,
  message?: AssertMessage,
): Promise<void>;
export function rejects(
  block: (() => Promise<unknown>) | Promise<unknown>,
  error: AssertPredicate,
  message?: AssertMessage,
): Promise<void>;
export async function rejects(block: unknown, error?: unknown, message?: AssertMessage): Promise<void> {
  __expects(await __rejection(block), error, message, "rejection", "rejects");
}

export function doesNotReject(
  block: (() => Promise<unknown>) | Promise<unknown>,
  message?: AssertMessage,
): Promise<void>;
export function doesNotReject(
  block: (() => Promise<unknown>) | Promise<unknown>,
  error: AssertPredicate,
  message?: AssertMessage,
): Promise<void>;
export async function doesNotReject(block: unknown, error?: unknown, message?: AssertMessage): Promise<void> {
  __expects_none(await __rejection(block), error, message, "rejection", "doesNotReject");
}
"#;
