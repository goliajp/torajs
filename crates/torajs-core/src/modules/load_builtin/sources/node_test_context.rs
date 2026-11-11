//! The source of the built-in `test` module, its test context: the
//! value a test's function and its hooks are called on and handed. It
//! carries the test's `name`, `test` (a subtest), `mock`, `diagnostic`,
//! `skip` and `todo` (which mark the running test), `plan` and `assert`
//! ([`super::node_test_plan`]) and its own hooks:
//! `before`, run at once, which a subtest waits for and fails with when
//! it throws or rejects; `after`, run once the test, its subtests and
//! the `afterEach` hooks around it have; and `beforeEach` and
//! `afterEach` for its subtests. They sit on `TestContext`'s prototype,
//! as Node's do. A member no code reads is not linked, nor is the part
//! of the runner that runs what it adds
//! (`ast::lower_builtin_wrapper_calls`).
//! It follows part one ([`super::node_test`]), whose declarations it
//! uses.

/// The pieces of the `test` module's source, in order.
pub(super) const MODULE: [&str; 4] = [
    super::node_test::SRC,
    SRC,
    super::node_test_run::SRC,
    super::node_test::TAIL_SRC,
];

const SRC: &str = r#"// a test's mocks are made on first use and restored once it ends
class TestContext {
  // untyped: the node arrives read back out of an `any[]` (a parent's
  // `children`), and a field typed with its class does not read such a
  // value back correctly; a stopgap around that compiler defect, typed
  // `__TestNode` again once the defect is fixed
  #test: any;
  constructor(t: any) {
    this.#test = t;
  }
  get name(): string {
    return this.#test.name;
  }
  get mock(): any {
    const t = this.#test;
    if (t.mocks === undefined) t.mocks = new __MockTracker();
    return t.mocks;
  }
  test(name?: any, options?: any, fn?: any): Promise<void> {
    // a subtest counts toward its test's plan
    __plan: {
      __plan_count(this.#test);
    }
    return __declare(false, name, options, fn, "", this.#test).done;
  }
  plan(count?: any, options?: any): void {
    __plan_set(this.#test, count, options);
  }
  get assert(): any {
    return __assert_for(this.#test, this);
  }
  // a line the report prints under the test's own, after any before it;
  // kept as given, it becomes a string when the test reports
  diagnostic(message: any): void {
    const t = this.#test;
    if (!Array.isArray(t.note)) t.note = t.note === undefined ? [] : [t.note];
    t.note.push(message);
  }
  // from the test's own function: it is reported skipped, or todo, and
  // runs on; the two share one message, the last given
  skip(message?: any): void {
    const t = this.#test;
    t.skip = message === undefined ? true : message;
    if (t.todo !== undefined) t.todo = t.skip;
  }
  todo(message?: any): void {
    const t = this.#test;
    t.todo = message === undefined ? true : message;
    if (t.skip !== undefined) t.skip = t.todo;
  }
  // the test is running: its own `before` hook runs now and fails it
  // when it throws or rejects; its subtests wait for it
  before(fn?: any, options?: any): void {
    const t = this.#test;
    const run = __call(fn, this);
    t.before.push(run);
    run.catch((e: any) => {
      if (!t.threw) __fail(t, e);
    });
  }
  after(fn?: any, options?: any): void {
    this.#test.after.push(fn);
  }
  beforeEach(fn?: any, options?: any): void {
    this.#test.beforeEach.push(fn);
  }
  afterEach(fn?: any, options?: any): void {
    __add_after_each(this.#test, fn);
  }
}

"#;
