// a top-level binding with no annotation asserts an `any` value into an
// object or array type, and a function body reads it: a value something
// else holds stays that same value, so a write through the other holder
// shows through the binding; a call's fresh result reads its fields
interface Foo {
  v: number;
}
class C {
  constructor(public v: number) {}
  twice(): number {
    return this.v * 2;
  }
}
const raw: any = JSON.parse('{"v":2}');
const f = raw as Foo;
const xs = (JSON.parse('[{"v":1}]') as any) as Foo[];
function rd(): number {
  return f.v + xs[0].v;
}
console.log(rd());
raw.v = 9;
console.log(rd(), f.v);

const n0: any = JSON.parse("[1.5,2,3]");
const ns = n0 as number[];
n0.push(4);
const c0: any = new C(7);
const c = c0 as C;
const nested0: any = JSON.parse('[[{"v":1}],[{"v":2}]]');
const nested = nested0 as Foo[][];
const fresh = JSON.parse('[{"v":5},{"v":6}]') as Foo[];
const freshNums = JSON.parse("[1,2,3]") as number[];
const freshAny = JSON.parse('[1,"a"]') as any[];
const lit = { v: 3 } as any;
const fromLit = lit as { v: number };
let moving = c0 as C;
function all(): string {
  return [
    ns.length,
    ns[0] + ns[3],
    c.v,
    c.twice(),
    nested[1][0].v,
    fresh[1].v + fresh.length,
    freshNums[2],
    freshAny.length,
    fromLit.v,
    moving.v,
  ].join(",");
}
console.log(all());
moving = new C(11);
lit.v = 30;
nested0[1][0].v = 20;
console.log(all());

const u: any = undefined;
const und = u as Foo;
const undArr = u as Foo[];
function absent(): string {
  return `${und === undefined} ${typeof undArr} ${und ?? "dflt"}`;
}
console.log(absent());
