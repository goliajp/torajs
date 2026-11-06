//! The source of the built-in `test` module (`node:test` only; the bare
//! name is a package): `test` / `it`, `describe` / `suite`, their
//! `skip` and `todo` forms and options, and the `before`, `after`,
//! `beforeEach` and `afterEach` hooks. A suite's body runs as it is
//! declared; the tests run one after another, in the order they were
//! declared, from a microtask queued by the first one, and a failure
//! does not stop the rest. A test or hook may return a promise, or take
//! a second parameter, `done`, and finish when it is called. A suite
//! whose body throws or rejects fails and its tests are cancelled. The
//! process exits with status 1 when a test failed or was cancelled.
//! A suite's body may return a promise: what it declares after an await
//! is the suite's, as long as no other suite body outside it is pending
//! too. Without async context tracking that cannot be told apart, so a
//! suite declared outside a pending body has its own body run once the
//! pending one settles (its output comes later than under Node).
//! Under `only`, a test that is not marked and holds no marked test is
//! left out, unreported, when anything else in its parent is marked (a
//! subtest's mark reaches its test and no further), and under
//! `--test-only` every such test in the root is.
//! A test's context runs subtests (`t.test`), and so does `test` called
//! from a running test: the one whose function is running, or else the
//! innermost one running. A subtest starts at once unless a sibling is
//! running; its test ends once they all have, and fails when one does;
//! one its test's function fails before it ends is cancelled, and one
//! started after its test finished runs at the root and fails.
//! `mock` is `internal/test_runner/mock`'s.
//! Not provided: timeouts, `snapshot` and `run`; a test's context
//! carries only its `name`, `test` and `mock`, and a hook that throws
//! fails the test it ran for with the hook's own error.

pub(super) const SRC: &str = r#"import {
  TestNode as __TestNode,
  reportEnd as __report_end,
  reportStart as __report_start,
  reportSummary as __report_summary,
  counts as __counts,
} from "node:internal/test_runner/reporter";
import { MockTracker as __MockTracker, resetMocks as __reset_mocks } from "node:internal/test_runner/mock";

const __root: __TestNode = new __TestNode("<root>", undefined, true, undefined, undefined, null);
// the suite whose body is running; a test or hook declared now is its
let __current: __TestNode = __root;
let __scheduled = false;
// the root's `before` hooks, which run as they are declared
const __root_before: Promise<void>[] = [];
// suites whose body returned a promise that has not settled, oldest first
const __building: __TestNode[] = [];
// suites declared outside a pending body, whose bodies wait for it
const __deferred: __TestNode[] = [];
const __CANCELLED = "test did not finish before its parent and was cancelled";
const __LATE = "test could not be started because its parent finished";
// the tests running, outermost first, and the one whose function is
// running now
const __active: __TestNode[] = [];
let __owner: any = null;
// a file run on its own, or by `tr test --test-only`, runs only the tests
// marked `only` (and what they hold) once one is; under `tr test` without
// the flag they all run, each marked one with a note that it needs it
const __test_only = process.env.TORAJS_TEST_ONLY === "1";
const __only_run = process.env.TORAJS_TEST_CONTEXT !== "child" || __test_only;
const __ONLY_NOTE = "'only' and 'runOnly' require the --test-only command-line option.";

function __noop(): void {}

function __is_thenable(v: any): boolean {
  return v !== null && (typeof v === "object" || typeof v === "function") && typeof v.then === "function";
}

// `name`, `options` and `fn` as a test or suite takes them, with the
// `skip` / `todo` its form adds
function __declare(suite: boolean, a: any, b: any, c: any, form: string, into: any): __TestNode {
  let name: any = a;
  let options: any = b;
  let fn: any = c;
  if (typeof name === "function") {
    fn = name;
    options = undefined;
  } else if (name !== null && typeof name === "object") {
    fn = options;
    options = name;
  } else if (typeof options === "function") {
    fn = options;
    options = undefined;
  }
  if (options === null || typeof options !== "object") options = {};
  if (typeof fn !== "function") fn = __noop;
  if (typeof name !== "string" || name === "") name = fn.name || "<anonymous>";
  let skip: any = form === "skip" ? true : options.skip;
  let todo: any = form === "todo" ? true : options.todo;
  if (skip === false) skip = undefined;
  if (todo === false) todo = undefined;
  // a subtest of a test that has finished runs, and fails, at the root
  const late = into !== null && into.finished;
  const parent = late ? __root : into !== null ? into : __parent();
  if (todo === undefined && parent.todo !== undefined) todo = true;
  const t = new __TestNode(name, fn, suite, skip, todo, parent);
  parent.children.push(t);
  if (late) __fail(t, __LATE);
  if (form === "only" || options.only) {
    t.only = true;
    // a test's own subtests are what its mark picks among
    for (let p: any = parent; p !== null; p = p.parent) {
      p.hasOnly = true;
      if (!p.suite) break;
    }
  }
  if (suite && skip === undefined) {
    if (__blocked(parent)) {
      __hold(t);
      __deferred.push(t);
    } else __build(t);
  }
  if (!parent.suite) __enqueue(parent, t);
  else if (parent === __root && !__scheduled) {
    __scheduled = true;
    Promise.resolve().then(__run_root);
  }
  return t;
}

function __within(s: any, outer: __TestNode): boolean {
  for (; s !== null; s = s.parent) if (s === outer) return true;
  return false;
}

// the suite a test or hook declared now belongs to: the one whose body
// is running, or a pending body's suite once that body has resumed
function __scope(): __TestNode {
  for (let i = __building.length - 1; i >= 0; i--) {
    const s = __building[i];
    if (s.resumed && __within(s, __current)) return s;
  }
  return __current;
}

// what a test or suite declared now belongs to: its suite, or else the
// test whose function is running, or else the innermost test whose
// function's promise is pending
function __parent(): __TestNode {
  const s = __scope();
  if (s !== __root) return s;
  if (__owner !== null) return __owner;
  for (let i = __active.length - 1; i >= 0; i--) if (__active[i].inBody) return __active[i];
  return s;
}

// a suite body outside `parent` is pending
function __blocked(parent: __TestNode): boolean {
  for (const s of __building) if (!__within(parent, s)) return true;
  return false;
}

function __hold(t: __TestNode): void {
  t.built = new Promise((resolve) => {
    t.buildEnd = resolve;
  });
}

function __fail(t: __TestNode, e: any): void {
  t.passed = false;
  t.threw = true;
  t.error = e;
}

function __broke(t: __TestNode, e: any): void {
  __fail(t, e);
  t.broken = true;
}

function __build(t: __TestNode): void {
  const outer = __current;
  __current = t;
  // queued ahead of every continuation of the body
  Promise.resolve().then(() => {
    t.resumed = true;
  });
  let r: any = undefined;
  try {
    r = t.body();
  } catch (e) {
    __broke(t, e);
  } finally {
    __current = outer;
  }
  if (!__is_thenable(r)) {
    if (t.built !== undefined) t.buildEnd(undefined);
    return;
  }
  if (t.built === undefined) __hold(t);
  __building.push(t);
  r.then(
    () => __built(t),
    (e: any) => {
      __broke(t, e);
      __built(t);
    },
  );
}

function __built(t: __TestNode): void {
  __building.splice(__building.indexOf(t), 1);
  t.buildEnd(undefined);
  while (__deferred.length > 0 && !__blocked(__deferred[0].parent)) {
    const next = __deferred[0];
    __deferred.shift();
    __build(next);
  }
}

// a function taking a second parameter is handed `done` and finishes
// when it is called, failing with a truthy argument
async function __call(fn: any, arg: any): Promise<void> {
  if (fn.length >= 2) {
    await new Promise((resolve, reject) => {
      fn(arg, (err?: any) => (err ? reject(err) : resolve(undefined)));
    });
    return;
  }
  const r = fn(arg);
  if (__is_thenable(r)) await r;
}

// the hooks of `kind` that apply to a test in `suite`: beforeEach
// outermost suite first, afterEach innermost first, each suite's in the
// order they were declared
function __each(suite: __TestNode, kind: string): any[] {
  const chain: __TestNode[] = [];
  for (let s: any = suite; s !== null; s = s.parent) chain.push(s);
  if (kind === "beforeEach") chain.reverse();
  const hooks: any[] = [];
  for (const s of chain) for (const h of kind === "beforeEach" ? s.beforeEach : s.afterEach) hooks.push(h);
  return hooks;
}

// a subtest starts at once when none of its siblings is running, and
// otherwise after them, in the order they were declared
function __enqueue(p: __TestNode, t: __TestNode): void {
  if (__left_out(p, t)) {
    t.settle(undefined);
    return;
  }
  p.queue.push(t);
  if (!p.draining) __next(p);
}

// starts `p`'s next subtest, whose end starts the one after it
function __next(p: __TestNode): void {
  while (p.queue.length > 0) {
    const t = p.queue.shift();
    if (t.doomed) __cancel(t);
    else {
      p.draining = true;
      __run(t);
      return;
    }
  }
  p.draining = false;
  if (p.drained !== undefined) p.drained(undefined);
}

// a test's mocks are made on first use and restored once it ends
function __context(t: __TestNode): any {
  return {
    name: t.name,
    test: (a?: any, b?: any, c?: any): Promise<void> => __declare(false, a, b, c, "", t).done,
    get mock(): any {
      if (t.mocks === undefined) t.mocks = new __MockTracker();
      return t.mocks;
    },
  };
}

// the subtests of `t` that have not finished are cancelled
function __doom(t: __TestNode): void {
  for (const c of t.children) if (!c.finished) c.doomed = true;
}

// a test's own function, which fails it the moment it throws, before a
// subtest it started can finish
function __body(t: __TestNode, ctx: any): any {
  const outer = __owner;
  __owner = t;
  try {
    return t.body(ctx);
  } catch (e) {
    __doom(t);
    throw e;
  } finally {
    __owner = outer;
  }
}

async function __run_test(t: __TestNode): Promise<void> {
  const ctx = __context(t);
  const sub = !t.parent.suite;
  const done = t.body.length >= 2;
  __active.push(t);
  try {
    for (const h of __each(t.parent, "beforeEach")) await __call(h, ctx);
    if (done) await __call(t.body, ctx);
    else {
      const r = __body(t, ctx);
      // node starts a subtest's next sibling six microtasks after its
      // function returns or its promise settles
      let ticks = sub ? 5 : 1;
      if (__is_thenable(r)) {
        t.inBody = true;
        try {
          await r;
        } finally {
          t.inBody = false;
        }
        if (sub) ticks = 4;
      }
      for (let i = 0; i < ticks; i++) await undefined;
    }
  } catch (e) {
    // the first error is the one reported
    if (!t.threw) __fail(t, e);
    __doom(t);
    if (!sub && !done) await undefined;
  }
  // a test ends once its subtests have, failing when one did
  if (t.draining)
    await new Promise((resolve) => {
      t.drained = resolve;
    });
  for (const c of t.children) if (!c.passed && c.todo === undefined) t.passed = false;
  __active.splice(__active.lastIndexOf(t), 1);
  for (const h of __each(t.parent, "afterEach")) {
    try {
      await __call(h, ctx);
    } catch (e) {
      if (!t.threw) __fail(t, e);
    }
  }
  __reset_mocks(t);
}

function __cancel(t: __TestNode): void {
  __report_start(t);
  t.passed = false;
  t.cancelled = true;
  t.threw = true;
  t.error = __CANCELLED;
  for (const c of t.children) __cancel(c);
  __report_end(t);
  t.settle(undefined);
}

async function __run_suite(s: __TestNode): Promise<void> {
  if (s.built !== undefined) await s.built;
  if (s.broken) {
    for (const c of s.children) __cancel(c);
    return;
  }
  try {
    for (const h of s.before) await __call(h, undefined);
  } catch (e) {
    s.passed = false;
    s.threw = true;
    s.error = e;
  }
  if (!s.threw) {
    for (let i = 0; i < s.children.length; i++) if (!__left_out(s, s.children[i])) await __run(s.children[i]);
    for (const c of s.children) if (!c.passed && c.todo === undefined) s.passed = false;
  }
  for (const h of s.after) {
    try {
      await __call(h, undefined);
    } catch (e) {
      if (!s.threw) {
        s.passed = false;
        s.threw = true;
        s.error = e;
      }
    }
  }
}

// a test left out of an `only` run: neither it nor anything under it
// is marked while something else in its parent is, or, under
// `--test-only`, it is in the root
function __left_out(parent: __TestNode, t: __TestNode): boolean {
  return __only_run && (parent.hasOnly || (parent === __root && __test_only)) && !t.only && !t.hasOnly;
}

async function __run(t: __TestNode): Promise<void> {
  __report_start(t);
  if (t.only && !__only_run) t.note = __ONLY_NOTE;
  const start = performance.now();
  if (t.skip === undefined) {
    if (t.suite) await __run_suite(t);
    else await __run_test(t);
  }
  t.duration = performance.now() - start;
  if (t.doomed) {
    t.passed = false;
    t.cancelled = true;
    t.threw = true;
    t.error = __CANCELLED;
  }
  __report_end(t);
  t.finished = true;
  if (!t.parent.suite) __next(t.parent);
  t.settle(undefined);
}

async function __run_root(): Promise<void> {
  for (const p of __root_before) await p;
  // node starts the tests once the microtask queue is empty; a pending
  // suite body is the part of that a test's output can show
  while (__building.length > 0) await __building[0].built;
  await __run_suite(__root);
  // console.log adds the last newline back
  const out = __report_summary(performance.now());
  console.log(out.endsWith("\n") ? out.slice(0, -1) : out);
  if (__counts.fail > 0 || __counts.cancelled > 0 || __root.threw) process.exit(1);
}

function __hook(kind: string): any {
  return (fn: any) => {
    const s = __scope();
    if (kind === "before") {
      // the root is already running: its `before` hook runs now
      if (s === __root)
        __root_before.push(
          __call(fn, undefined).catch((e: any) => {
            __root.passed = false;
            __root.threw = true;
            __root.error = e;
          }),
        );
      else s.before.push(fn);
    } else if (kind === "after") s.after.push(fn);
    else if (kind === "beforeEach") s.beforeEach.push(fn);
    else s.afterEach.push(fn);
  };
}

export function test(name?: any, options?: any, fn?: any): Promise<void> {
  return __declare(false, name, options, fn, "", null).done;
}
test.skip = (name?: any, options?: any, fn?: any): Promise<void> => __declare(false, name, options, fn, "skip", null).done;
test.todo = (name?: any, options?: any, fn?: any): Promise<void> => __declare(false, name, options, fn, "todo", null).done;
test.only = (name?: any, options?: any, fn?: any): Promise<void> => __declare(false, name, options, fn, "only", null).done;

export function describe(name?: any, options?: any, fn?: any): Promise<void> {
  return __declare(true, name, options, fn, "", null).done;
}

describe.skip = (name?: any, options?: any, fn?: any): Promise<void> => __declare(true, name, options, fn, "skip", null).done;
describe.todo = (name?: any, options?: any, fn?: any): Promise<void> => __declare(true, name, options, fn, "todo", null).done;
describe.only = (name?: any, options?: any, fn?: any): Promise<void> => __declare(true, name, options, fn, "only", null).done;

export const mock = new __MockTracker();
test.mock = mock;

export const it = test;
export const suite = describe;
export const before = __hook("before");
export const after = __hook("after");
export const beforeEach = __hook("beforeEach");
export const afterEach = __hook("afterEach");

test.test = test;
test.it = test;
test.describe = describe;
test.suite = describe;
test.before = before;
test.after = after;
test.beforeEach = beforeEach;
test.afterEach = afterEach;

export default test;
"#;
