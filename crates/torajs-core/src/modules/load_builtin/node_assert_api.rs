//! The `assert` module's source, part three: the comparisons (`ok`,
//! `equal`, `strictEqual`, the deep checks and their negations),
//! `fail`, `match` / `doesNotMatch` and `ifError`; and, last, the
//! default export, which as in Node is `ok` carrying every check as a
//! property, with `strict` the same set whose `equal` family is the
//! strict one. The `assert/strict` module exports that strict set.

pub(super) const SRC: &str = r#"
// a class, a RegExp, a validation function or a validation object:
// Node's union of these is every object
export type AssertPredicate = object;

// a failure whose message the check wrote itself, flagged as generated
// or not as Node flags it
function __failure_text(
  actual: unknown,
  expected: unknown,
  message: string,
  operator: string,
  generated: boolean,
): AssertionError {
  const err = new AssertionError({ actual, expected, operator, message });
  err.generatedMessage = generated;
  return err;
}

export function ok(value: unknown, message?: AssertMessage): asserts value {
  if (!value) throw __failure(value, true, message, "==");
}

export function equal(actual: unknown, expected: unknown, message?: AssertMessage): void {
  if (actual != expected && !(Number.isNaN(actual) && Number.isNaN(expected)))
    throw __failure(actual, expected, message, "==");
}

export function notEqual(actual: unknown, expected: unknown, message?: AssertMessage): void {
  if (actual == expected || (Number.isNaN(actual) && Number.isNaN(expected)))
    throw __failure(actual, expected, message, "!=");
}

export function strictEqual<T>(actual: unknown, expected: T): asserts actual is T;
export function strictEqual<T>(actual: unknown, expected: T, message: AssertMessage): asserts actual is T;
export function strictEqual(actual: unknown, expected: unknown, message?: AssertMessage): void {
  if (!Object.is(actual, expected)) throw __failure(actual, expected, message, "strictEqual");
}

export function notStrictEqual(actual: unknown, expected: unknown, message?: AssertMessage): void {
  if (Object.is(actual, expected)) throw __failure(actual, expected, message, "notStrictEqual");
}

export function deepEqual(actual: unknown, expected: unknown, message?: AssertMessage): void {
  if (!__deep_equal(actual, expected, false)) throw __failure(actual, expected, message, "deepEqual");
}

export function notDeepEqual(actual: unknown, expected: unknown, message?: AssertMessage): void {
  if (__deep_equal(actual, expected, false)) throw __failure(actual, expected, message, "notDeepEqual");
}

export function deepStrictEqual<T>(actual: unknown, expected: T): asserts actual is T;
export function deepStrictEqual<T>(actual: unknown, expected: T, message: AssertMessage): asserts actual is T;
export function deepStrictEqual(actual: unknown, expected: unknown, message?: AssertMessage): void {
  if (!__deep_equal(actual, expected, true)) throw __failure(actual, expected, message, "deepStrictEqual");
}

export function notDeepStrictEqual(actual: unknown, expected: unknown, message?: AssertMessage): void {
  if (__deep_equal(actual, expected, true)) throw __failure(actual, expected, message, "notDeepStrictEqual");
}

export function fail(message?: AssertMessage): never {
  if (message instanceof Error) throw message;
  if (message === undefined) throw __failure_text(undefined, undefined, "Failed", "fail", true);
  throw __failure_text(undefined, undefined, message, "fail", false);
}

function __match(
  string: unknown,
  regexp: RegExp,
  message: AssertMessage | undefined,
  operator: string,
): void {
  if (!(regexp instanceof RegExp))
    throw new __CodedTypeError(
      'The "regexp" argument must be an instance of RegExp.' + __received(regexp),
      "ERR_INVALID_ARG_TYPE",
    );
  const want = operator === "match";
  if (typeof string === "string" && (regexp.exec(string) !== null) === want) return;
  if (message instanceof Error) throw message;
  if (message !== undefined) throw __failure_text(string, regexp, message, operator, false);
  const text =
    typeof string !== "string"
      ? 'The "string" argument must be of type string. Received type ' +
        typeof string +
        " (" +
        __inspect(string, false) +
        ")"
      : (want
          ? "The input did not match the regular expression "
          : "The input was expected to not match the regular expression ") +
        __inspect(regexp, false) +
        ". Input:\n\n" +
        __inspect(string, false) +
        "\n";
  throw __failure_text(string, regexp, text, operator, true);
}

export function match(value: string, regExp: RegExp, message?: AssertMessage): void {
  __match(value, regExp, message, "match");
}

export function doesNotMatch(value: string, regExp: RegExp, message?: AssertMessage): void {
  __match(value, regExp, message, "doesNotMatch");
}

export function ifError(value: unknown): void {
  if (value === null || value === undefined) return;
  let text = "ifError got unwanted exception: ";
  const v: any = value;
  if (typeof v === "object" && typeof v.message === "string") {
    if (v.message.length === 0 && v.constructor) text += v.constructor.name;
    else text += v.message;
  } else {
    text += __inspect(v, false);
  }
  throw __failure_text(value, null, text, "ifError", false);
}
"#;

pub(super) const DEFAULT_SRC: &str = r#"

export function strict(value: unknown, message?: AssertMessage): asserts value {
  if (!value) throw __failure(value, true, message, "==");
}

ok.ok = ok;
ok.equal = equal;
ok.notEqual = notEqual;
ok.strictEqual = strictEqual;
ok.notStrictEqual = notStrictEqual;
ok.deepEqual = deepEqual;
ok.notDeepEqual = notDeepEqual;
ok.deepStrictEqual = deepStrictEqual;
ok.notDeepStrictEqual = notDeepStrictEqual;
ok.throws = throws;
ok.doesNotThrow = doesNotThrow;
ok.rejects = rejects;
ok.doesNotReject = doesNotReject;
ok.fail = fail;
ok.match = match;
ok.doesNotMatch = doesNotMatch;
ok.ifError = ifError;
ok.AssertionError = AssertionError;
ok.strict = strict;

strict.ok = ok;
strict.equal = strictEqual;
strict.notEqual = notStrictEqual;
strict.strictEqual = strictEqual;
strict.notStrictEqual = notStrictEqual;
strict.deepEqual = deepStrictEqual;
strict.notDeepEqual = notDeepStrictEqual;
strict.deepStrictEqual = deepStrictEqual;
strict.notDeepStrictEqual = notDeepStrictEqual;
strict.throws = throws;
strict.doesNotThrow = doesNotThrow;
strict.rejects = rejects;
strict.doesNotReject = doesNotReject;
strict.fail = fail;
strict.match = match;
strict.doesNotMatch = doesNotMatch;
strict.ifError = ifError;
strict.AssertionError = AssertionError;
strict.strict = strict;

export default ok;
"#;

pub(super) const STRICT_SRC: &str = r#"import { strict as __strict } from "node:assert";
export default __strict;
export {
  AssertionError,
  ok,
  strict,
  strictEqual as equal,
  notStrictEqual as notEqual,
  deepStrictEqual as deepEqual,
  notDeepStrictEqual as notDeepEqual,
  strictEqual,
  notStrictEqual,
  deepStrictEqual,
  notDeepStrictEqual,
  throws,
  doesNotThrow,
  rejects,
  doesNotReject,
  fail,
  match,
  doesNotMatch,
  ifError,
} from "node:assert";
"#;
