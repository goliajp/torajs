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

async function __run_test(t: __TestNode): Promise<void> {
  // held as `any`: typed with its class, this local makes the
  // function's state machine several times larger
  const ctx: any = new TestContext(t);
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
  // the test's own `after` hooks, which its context adds: a program that
  // reads no context's `after` links no part of this block (a labeled
  // block, not a labeled loop, which the for-of desugar would wrap)
  __after_hooks: {
    for (const h of t.after) {
      try {
        await __call(h, ctx);
      } catch (e) {
        if (!t.threw) __fail(t, e);
      }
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

"#;
