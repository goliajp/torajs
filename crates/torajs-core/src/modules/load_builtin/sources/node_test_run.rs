//! The source of the built-in `test` module, part two: running a test,
//! a suite and the root, cancelling, and the `only` filter. Part one
//! ([`super::node_test`]) declares tests and hooks and holds the
//! exports.

pub(super) const SRC: &str = r#"// the subtests of `t` that have not finished are cancelled
function __doom(t: __TestNode): void {
  for (const c of t.children) if (!c.finished) c.doomed = true;
}

// a test's own function, which fails it the moment it throws, before a
// subtest it started can finish
function __body(t: __TestNode, ctx: any): any {
  const outer = __owner;
  __owner = t;
  try {
    return Reflect.apply(t.body, ctx, [ctx]);
  } catch (e) {
    __doom(t);
    throw e;
  } finally {
    __owner = outer;
  }
}

// runs `hooks` one after another, each on `ctx`; the first error fails
// `t`, and the rest still run
async function __run_hooks(hooks: any[], ctx: any, t: __TestNode): Promise<void> {
  for (const h of hooks) {
    try {
      await __call(h, ctx);
    } catch (e) {
      if (!t.threw) __fail(t, e);
    }
  }
}

async function __run_test(t: __TestNode): Promise<void> {
  // held as `any`: typed with its class, this local makes the
  // function's state machine several times larger
  const ctx: any = new TestContext(t);
  const sub = !t.parent.suite;
  const done = t.body.length >= 2;
  __active.push(t);
  try {
    // its test's own `before` hook failed it (`__run`): its function is
    // not called
    __before_hooks: {
      if (t.broken) throw t.error;
    }
    __plan: {
      __plan_start(t);
    }
    for (const h of t.parent.beforeEach) await __call(h, ctx);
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
  // its plan is checked once its subtests have finished: a program that
  // reads no context's `plan` and gives no test a `plan` option links
  // no part of this block
  __plan: {
    await __plan_end(t);
  }
  for (const c of t.children) if (!c.passed && c.todo === undefined) t.passed = false;
  __active.splice(__active.lastIndexOf(t), 1);
  await __run_hooks(t.parent.afterEach, ctx, t);
  // the test's own `after` hooks, which its context adds: a program that
  // reads no context's `after` links no part of this block
  __after_hooks: {
    await __run_hooks(t.after, ctx, t);
  }
  // the `assert` object its context made goes: a program that reads no
  // context's `assert` links no part of this block
  __assert: {
    __assert_end(ctx);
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
    __fail(s, e);
  }
  if (!s.threw) {
    for (let i = 0; i < s.children.length; i++) if (!__left_out(s, s.children[i])) await __run(s.children[i]);
    for (const c of s.children) if (!c.passed && c.todo === undefined) s.passed = false;
  }
  await __run_hooks(s.after, undefined, s);
}

// a test left out of an `only` run: neither it nor anything under it
// is marked while something else in its parent is, or, under
// `--test-only`, it is in the root
function __left_out(parent: __TestNode, t: __TestNode): boolean {
  return __only_run && (parent.hasOnly || (parent === __root && __test_only)) && !t.only && !t.hasOnly;
}

// a test or suite, as it starts, takes on its parent's `beforeEach` and
// `afterEach` hooks as they are then, to run around its subtests after
// and before its own
function __inherit(t: __TestNode): void {
  const each: any[] = [];
  for (const h of t.parent.beforeEach) each.push(h);
  for (const h of t.beforeEach) each.push(h);
  t.beforeEach = each;
  for (const h of t.parent.afterEach) t.afterEach.push(h);
}

// `fn` as `t`'s next own `afterEach` hook: after its other own ones,
// before the ones it took on
function __add_after_each(t: __TestNode, fn: any): void {
  const list = t.afterEach;
  list.push(fn);
  for (let i = list.length - 1; i > t.ownAfterEach; i--) list[i] = list[i - 1];
  list[t.ownAfterEach++] = fn;
}

async function __run(t: __TestNode): Promise<void> {
  __report_start(t);
  if (t.only && !__only_run) t.note = __ONLY_NOTE;
  const start = performance.now();
  __inherit(t);
  // a test's subtest or suite, skipped or not, waits for the test's own
  // `before` hooks and fails, not run, when one did: a program that
  // reads no context's `before` links no part of this block
  __before_hooks: {
    if (!t.parent.suite)
      try {
        for (const p of t.parent.before) await p;
      } catch (e) {
        __broke(t, e);
      }
  }
  if (t.skip === undefined) {
    if (t.suite) await __run_suite(t);
    else await __run_test(t);
  }
  t.duration = performance.now() - start;
  // diagnostics become strings as the test reports: a program that
  // reads no context's `diagnostic` links no part of this block
  __diagnostics: {
    if (Array.isArray(t.note)) t.note = t.note.map((v: any) => `${v}`).join("\n" + "  ".repeat(t.nesting) + "ℹ ");
  }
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

"#;
