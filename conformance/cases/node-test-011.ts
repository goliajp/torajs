// normalize: test-durations
// node:test: a mock function is a constructor when its original is one:
// `new` on it constructs through the implementation, the instance's
// prototype is the original's, and the call records the instance as
// both its `this` and its `result` and the original as its `target`; a
// mock of an arrow function is no constructor and `new` on it throws
// before anything is recorded; the expected output is Node's
import { test } from "node:test";

// at the top level: tr does not yet construct a class declared in a
// function body through a runtime value
class K {
  v: number;
  constructor(v: number) {
    this.v = v;
  }
}

test("new on a mock", (t: any) => {
  function Point(this: any, x: number, y: number) {
    this.x = x;
    this.y = y;
  }
  Point.prototype.sum = function (this: any) {
    return this.x + this.y;
  };
  const P = t.mock.fn(Point);
  const p = new P(1, 2);
  console.log("point", p instanceof Point, p instanceof P, p.x, p.y, p.sum());
  const c = P.mock.calls[0];
  console.log("call", c.arguments.length, c.arguments[0], c.arguments[1], c.target === Point, c.this === p, c.result === p, c.error);
  P.call({ tag: 1 }, 3, 4);
  const d = P.mock.calls[1];
  console.log("plain call", d.target, d.this.tag, d.result, d.this.x);

  const KM = t.mock.fn(K);
  const k = new KM(5);
  console.log("class", k instanceof K, k.v, KM.mock.calls[0].target === K, KM.mock.calls[0].result === k);
  try {
    KM(1);
  } catch (e: any) {
    console.log("class called:", e instanceof TypeError, KM.mock.calls[1].error === e, KM.mock.calls[1].target);
  }

  const R = t.mock.fn(function () {
    return { r: 1 };
  });
  const r = new R();
  console.log("object result", r.r, R.mock.calls[0].result === r, R.mock.calls[0].this === r);

  const E = t.mock.fn();
  const e = new E();
  console.log("no original", typeof e, E.mock.calls[0].result === e, E.mock.calls[0].target === E);

  const I = t.mock.fn(Point, function (this: any, x: number) {
    this.x = x * 10;
  });
  const i = new I(2);
  console.log("implementation", i.x, i instanceof Point, I.mock.calls[0].target === Point);

  const A = t.mock.fn(() => 1);
  try {
    new A();
  } catch (err: any) {
    console.log("arrow:", err instanceof TypeError, A.mock.callCount());
  }
});
