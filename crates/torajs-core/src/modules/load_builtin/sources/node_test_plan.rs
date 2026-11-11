//! The source of the `internal/test_runner/plan` module, which only the
//! `test` module imports: a test's plan and its context's `assert`
//! object. A test's plan (its context's `plan`, or its `plan`
//! option, set as it starts) counts each check its context's `assert`
//! makes and each subtest its context starts; once the test's function
//! and its subtests have finished, a count other than the plan's fails
//! the test, or, with `wait`, is waited for, for ever (`true`) or, under
//! Node, up to a number of milliseconds, after which the test is
//! cancelled; tr has no timers yet, so that limit is not armed. An
//! `assert` object counts toward the plan its test had when the object
//! was made, as Node's does. Its checks are `assert`'s own; Node's
//! `partialDeepStrictEqual`, `snapshot`, `fileSnapshot` and its mock
//! checks (`called`, `callCount`, `lastCalledWith`, `nthCalledWith`) are
//! not provided. The `test` module reads this module only from the
//! members and runner blocks a program that reads no context's `plan`
//! or `assert`, and gives no test a `plan` option, does not link
//! (`ast::lower_builtin_wrapper_calls`); it is walked after every other
//! module the program reaches statically (`load_builtin::walks_late`),
//! so what those land is named as it would be without it.

pub(super) const PLAN_SRC: &str = r#"import {
  deepEqual as __a_deep_equal,
  deepStrictEqual as __a_deep_strict_equal,
  doesNotMatch as __a_does_not_match,
  doesNotReject as __a_does_not_reject,
  doesNotThrow as __a_does_not_throw,
  equal as __a_equal,
  fail as __a_fail,
  ifError as __a_if_error,
  match as __a_match,
  notDeepEqual as __a_not_deep_equal,
  notDeepStrictEqual as __a_not_deep_strict_equal,
  notEqual as __a_not_equal,
  notStrictEqual as __a_not_strict_equal,
  ok as __a_ok,
  rejects as __a_rejects,
  strictEqual as __a_strict_equal,
  throws as __a_throws,
} from "node:assert";
import { CodedTypeError as __PlanTypeError, received as __plan_received } from "node:internal/util/inspect";

class __PlanRangeError extends RangeError {
  code: string;
  constructor(message: string) {
    super(message);
    this.code = "ERR_OUT_OF_RANGE";
  }
  toString(): string {
    return this.name + " [" + this.code + "]: " + this.message;
  }
}

// what Node's test runner throws for a misused context
class __PlanFailure extends Error {
  code: string;
  failureType: string;
  cause: any;
  constructor(message: string) {
    super(message);
    this.code = "ERR_TEST_FAILURE";
    this.failureType = "testCodeFailure";
    this.cause = message;
  }
  toString(): string {
    return this.name + " [" + this.code + "]: " + this.message;
  }
}

class __TestPlan {
  test: any;
  expected: number;
  actual: number = 0;
  // `options.wait`: undefined, a boolean or a limit in milliseconds
  wait: any;
  // while the test waits for its count: what ends the wait
  met: any = undefined;
  constructor(test: any, expected: number, wait: any) {
    this.test = test;
    this.expected = expected;
    this.wait = wait;
  }
}

// the plans of the tests running with one, the `plan` options of tests
// not yet started, and the `assert` object each context made
const __plans: any[] = [];
const __plan_options: any[] = [];
const __asserts: any[] = [];

export function planOf(t: any): any {
  for (const p of __plans) if (p.test === t) return p;
  return undefined;
}

// Node's ERR_OUT_OF_RANGE names an integer past 2 ** 32 with
// separators between its groups of three digits
function __plan_shown(v: number): string {
  if (!Number.isInteger(v) || Math.abs(v) <= 4294967296) return Object.is(v, -0) ? "-0" : String(v);
  let s = String(Math.abs(v));
  let out = "";
  for (; s.length > 3; s = s.slice(0, -3)) out = "_" + s.slice(-3) + out;
  return (v < 0 ? "-" : "") + s + out;
}

function __plan_range(name: string, range: string, v: number): __PlanRangeError {
  return new __PlanRangeError('The value of "' + name + '" is out of range. It must be ' + range + ". Received " + __plan_shown(v));
}

export function set(t: any, count: any, options: any): void {
  if (planOf(t) !== undefined) throw new __PlanFailure("cannot set plan more than once");
  if (typeof count !== "number")
    throw new __PlanTypeError('The "count" argument must be of type number.' + __plan_received(count), "ERR_INVALID_ARG_TYPE");
  if (!Number.isInteger(count)) throw __plan_range("count", "an integer", count);
  if (count < 0 || count > 4294967295) throw __plan_range("count", ">= 0 && <= 4294967295", count);
  if (options === undefined) options = {};
  if (options === null || typeof options !== "object" || Array.isArray(options))
    throw new __PlanTypeError('The "options" argument must be of type object.' + __plan_received(options), "ERR_INVALID_ARG_TYPE");
  const wait = options.wait;
  if (typeof wait === "number") {
    if (!(wait >= 0 && wait <= 2147483647)) throw __plan_range("options.wait", ">= 0 && <= 2147483647", wait);
  } else if (wait !== undefined && typeof wait !== "boolean")
    throw new __PlanTypeError(
      'The "options.wait" property must be one of type boolean or number.' + __plan_received(wait),
      "ERR_INVALID_ARG_TYPE",
    );
  __plans.push(new __TestPlan(t, count, wait));
}

function __plan_count(p: any): void {
  if (p === undefined) return;
  p.actual++;
  if (p.met !== undefined && p.actual === p.expected) p.met(undefined);
}

// a subtest its context starts counts toward its test's plan
export function count(t: any): void {
  __plan_count(planOf(t));
}

// a test declared with a `plan` option
export function option(t: any, n: any): void {
  __plan_options.push({ test: t, count: n });
}

// a test's `plan` option, which it takes on as it starts unless its
// function set one
export function start(t: any): void {
  for (let i = 0; i < __plan_options.length; i++)
    if (__plan_options[i].test === t) {
      const count = __plan_options[i].count;
      __plan_options.splice(i, 1);
      if (planOf(t) === undefined) set(t, count, undefined);
      return;
    }
}

// once the test's function and subtests have finished: a count off the
// plan fails it, or is waited for
export async function end(t: any): Promise<void> {
  const p = planOf(t);
  if (p === undefined) return;
  __plans.splice(__plans.indexOf(p), 1);
  if (t.threw || p.actual === p.expected) return;
  if (p.wait === undefined || p.wait === false) {
    t.passed = false;
    t.threw = true;
    t.error = "plan expected " + p.expected + " assertions but received " + p.actual;
    return;
  }
  // tr has no timers yet: a limit in milliseconds is not armed, and the
  // test waits for its count however long that takes
  await new Promise((resolve) => {
    p.met = resolve;
  });
  p.met = undefined;
}

// the `assert` object of the context `ctx` of the test `t`
export function assertFor(t: any, ctx: any): any {
  for (const a of __asserts) if (a.ctx === ctx) return a.value;
  const plan = planOf(t);
  const checks: any = {
    deepEqual: __a_deep_equal,
    deepStrictEqual: __a_deep_strict_equal,
    doesNotMatch: __a_does_not_match,
    doesNotReject: __a_does_not_reject,
    doesNotThrow: __a_does_not_throw,
    equal: __a_equal,
    fail: __a_fail,
    ifError: __a_if_error,
    match: __a_match,
    notDeepEqual: __a_not_deep_equal,
    notDeepStrictEqual: __a_not_deep_strict_equal,
    notEqual: __a_not_equal,
    notStrictEqual: __a_not_strict_equal,
    rejects: __a_rejects,
    strictEqual: __a_strict_equal,
    throws: __a_throws,
  };
  const value: any = Object.create(null);
  for (const name of Object.keys(checks)) {
    const check = checks[name];
    value[name] = (...args: any[]) => {
      __plan_count(plan);
      return Reflect.apply(check, ctx, args);
    };
  }
  value.ok = function ok(...args: any[]): void {
    __plan_count(plan);
    Reflect.apply(__a_ok, ctx, args);
  };
  __asserts.push({ ctx: ctx, value: value });
  return value;
}

export function assertEnd(ctx: any): void {
  for (let i = 0; i < __asserts.length; i++)
    if (__asserts[i].ctx === ctx) {
      __asserts.splice(i, 1);
      return;
    }
}

"#;
