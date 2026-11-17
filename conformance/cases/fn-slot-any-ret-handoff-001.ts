// A closure whose body answers a value of unknown type, handed through a
// boundary that declares a concrete function type and then on into
// another slot: each call through the second slot answers what the
// closure returned.

type F = (s: string) => boolean;

function maker(): F {
  return (s: string) => /k+/.test(s);
}

function mk(): { f: F } {
  return { f: (s: string) => /k+/.test(s) };
}

function show(tag: string, b: boolean): void {
  console.log(tag, b, b === false, "v=" + b);
}

// element writes
const a1: F[] = [];
a1.push(maker());
show("push", a1[0]("x"));
const a2: F[] = [];
a2.unshift(maker());
show("unshift", a2[0]("x"));
const a3: F[] = [(s: string): boolean => true];
a3[0] = maker();
show("index", a3[0]("x"));
const a4: F[] = [(s: string): boolean => true];
a4.splice(0, 1, maker());
show("splice", a4[0]("x"));
const a5: F[] = [(s: string): boolean => true];
a5.fill(maker());
show("fill", a5[0]("x"));
const a6: F[] = [(s: string): boolean => true];
const withed = a6.with(0, maker());
show("with", withed[0]("x"));
const withLit = a6.with(0, (s: string) => /k+/.test(s));
show("with-literal", withLit[0]("x"));
const spliced = a6.toSpliced(0, 1, maker());
show("toSpliced", spliced[0]("x"));

// arrays a builtin makes
const mapped = [1].map(() => maker());
show("map", mapped[0]("x"));
const fromed: F[] = Array.from([1], () => maker());
show("from", fromed[0]("x"));
const none: F[] = [];
const joined = none.concat(maker());
show("concat", joined[0]("x"));

// handed on through an operator
function pickOr(f: F | undefined): F {
  return f || maker();
}
show("or", pickOr(undefined)("x"));
function pickAnd(f: F): F {
  return f && maker();
}
show("and", pickAnd((s: string): boolean => true)("x"));
const viaAs = maker() as F;
show("as", viaAs("x"));
const boxed: any = maker();
const viaAnyAs = boxed as F;
show("any-as", viaAnyAs("x"));
const viaComma = (1, maker());
show("comma", viaComma("x"));

// a function body storing into a top-level binding
let g: F = (s: string): boolean => true;
function set(): void {
  g = maker();
}
set();
show("outer-let", g("x"));

// a field read handed on
const fieldLit = [mk().f];
show("field-arr", fieldLit[0]("x"));
const fieldLet = mk().f;
show("field-let", fieldLet("x"));
const fieldAnn: F = mk().f;
show("field-ann", fieldAnn("x"));
function use(h: F): boolean {
  return h("x");
}
show("field-arg", use(mk().f));
const o = mk();
const fieldArr: F[] = [o.f];
show("field-binding", fieldArr[0]("x"));
const fieldPush: F[] = [];
fieldPush.push(mk().f);
show("field-push", fieldPush[0]("kk"));

// a step object's value, and a generator's
function step(): { value: F; done: boolean } {
  const y = maker();
  return { value: y as F, done: false };
}
show("step", step().value("x"));
function* gen(): Generator<F> {
  yield maker();
}
for (const f of gen()) show("yield", f("x"));
