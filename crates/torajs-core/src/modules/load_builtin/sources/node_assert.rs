//! The `assert` module's source, part one: `AssertionError` and the
//! messages a failed check generates. Each message's first line is the
//! one Node prints (the comparison's header, or `actual == expected`);
//! what follows is both values in full rather than Node's line diff.
//! Values are named by the `inspect` that `util` exports: with its
//! defaults for `ifError` and the regular-expression checks, with the
//! options of Node's assertion errors (one entry per line, keys sorted)
//! for the comparisons.

pub(super) const SRC: &str = r#"import {
  CodedTypeError as __CodedTypeError,
  inspectWith as __inspect_with,
  received as __received,
  typeText as __type_text,
} from "node:internal/util/inspect";
import { deepEqual as __deep_equal } from "node:internal/util/comparisons";
export type AssertMessage = string | Error;

export interface AssertionErrorOptions {
  message?: string;
  actual?: unknown;
  expected?: unknown;
  operator?: string;
}

// how assertion messages name a value: Node's `util.inspect`, either
// with its defaults or with the options Node's assertion errors use
// (every entry on its own line, keys sorted, no depth limit); built
// per message, so a program that fails no check builds none
function __inspect(v: unknown, expanded: boolean): string {
  if (!expanded) return __inspect_with(v, undefined);
  return __inspect_with(v, {
    compact: false,
    customInspect: false,
    depth: 1000,
    maxArrayLength: Infinity,
    showHidden: false,
    showProxy: false,
    sorted: true,
    getters: true,
  });
}

// the `actual` / `expected` pair each comparison prints in its message
function __op_text(op: string): string {
  switch (op) {
    case "deepStrictEqual":
      return "Expected values to be strictly deep-equal:";
    case "strictEqual":
      return "Expected values to be strictly equal:";
    case "strictEqualObject":
      return 'Expected "actual" to be reference-equal to "expected":';
    case "deepEqual":
      return "Expected values to be loosely deep-equal:";
    case "notDeepStrictEqual":
      return 'Expected "actual" not to be strictly deep-equal to:';
    case "notStrictEqual":
      return 'Expected "actual" to be strictly unequal to:';
    case "notStrictEqualObject":
      return 'Expected "actual" not to be reference-equal to "expected":';
    case "notDeepEqual":
      return 'Expected "actual" not to be loosely deep-equal to:';
    case "notIdentical":
      return "Values have same structure but are not reference-equal:";
    case "notDeepEqualUnequal":
      return "Expected values not to be loosely deep-equal:";
  }
  return op;
}

function __is_obj(v: unknown): boolean {
  return typeof v === "object" && v !== null;
}

// the strict comparisons' message: a header, then the two values
function __diff_message(actual: unknown, expected: unknown, operator: string): string {
  let op = operator;
  if (
    op === "strictEqual" &&
    ((__is_obj(actual) && __is_obj(expected)) ||
      (typeof actual === "function" && typeof expected === "function"))
  )
    op = "strictEqualObject";
  const left = __inspect(actual, true);
  const right = __inspect(expected, true);
  const simple = !left.includes("\n") && !right.includes("\n") && (!__is_obj(actual) || !__is_obj(expected));
  if (simple) {
    let len = left.length + right.length;
    if (typeof actual === "string") len -= 2;
    if (typeof expected === "string") len -= 2;
    if (len <= 12 && (actual !== 0 || expected !== 0)) return __op_text(op) + "\n\n" + left + " !== " + right + "\n";
  } else if (left === right) {
    return __op_text("notIdentical") + "\n\n" + left + "\n";
  }
  // every line of each side, not a line diff
  return __op_text(op) + "\n+ actual - expected\n\n" + __prefixed("+ ", left) + __prefixed("- ", right);
}

function __prefixed(mark: string, text: string): string {
  let out = "";
  for (const line of text.split("\n")) out += mark + line + "\n";
  return out;
}

function __generated(actual: unknown, expected: unknown, operator: string): string {
  if (operator === "deepStrictEqual" || operator === "strictEqual")
    return __diff_message(actual, expected, operator);
  if (operator === "notDeepStrictEqual" || operator === "notStrictEqual") {
    let base = __op_text(operator);
    if (operator === "notStrictEqual" && (__is_obj(actual) || typeof actual === "function"))
      base = __op_text("notStrictEqualObject");
    const res = __inspect(actual, true);
    if (res.includes("\n")) return base + "\n\n" + res + "\n";
    return base + (res.length > 5 ? "\n\n" : " ") + res;
  }
  const res = __inspect(actual, true);
  const other = __inspect(expected, true);
  if (operator === "notDeepEqual" && res === other) return __op_text(operator) + "\n\n" + res;
  if (operator === "deepEqual")
    return __op_text(operator) + "\n\n" + res + "\n\nshould loosely deep-equal\n\n" + other;
  if (operator === "notDeepEqual")
    return __op_text("notDeepEqualUnequal") + "\n\n" + res + "\n\nshould not loosely deep-equal\n\n" + other;
  return res + " " + operator + " " + other;
}

// the own properties in Node's order, which `inspect` shows them in
export class AssertionError extends Error {
  generatedMessage: boolean;
  code: string;
  actual: unknown;
  expected: unknown;
  operator: string | undefined;
  diff: string;
  constructor(options: AssertionErrorOptions) {
    super(
      options.message !== undefined
        ? String(options.message)
        : __generated(options.actual, options.expected, String(options.operator)),
    );
    this.generatedMessage = options.message === undefined;
    // as in Node, `name` is not enumerable and the stack names the code
    const hidden = { enumerable: false, writable: true, configurable: true };
    Object.defineProperty(this, "name", { ...hidden, value: "AssertionError" });
    Object.defineProperty(this, "stack", { ...hidden, value: "AssertionError [ERR_ASSERTION]: " + this.message });
    this.code = "ERR_ASSERTION";
    this.actual = options.actual;
    this.expected = options.expected;
    this.operator = options.operator;
    this.diff = "simple";
  }
  toString(): string {
    return this.name + " [" + this.code + "]: " + this.message;
  }
}

// what a failed check throws: an Error the caller passed as the message,
// else an assertion error with the caller's message or the one the
// comparison generates
function __failure(
  actual: unknown,
  expected: unknown,
  message: AssertMessage | undefined,
  operator: string,
): Error {
  if (message === undefined) return new AssertionError({ actual, expected, operator });
  if (message instanceof Error) return message;
  return new AssertionError({ actual, expected, operator, message });
}
"#;
