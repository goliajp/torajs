// An optional call whose method misses — `xs?.at(9)`, `xs?.find(..)`
// with no match, `xs?.pop()` on an empty array — answers undefined,
// the same value the plain call answers, whatever the element type.
class P {
  constructor(public n: number) {}
}

function atOob(xs: number[] | undefined) {
  const v = xs?.at(7);
  console.log(v, typeof v, v === undefined);
}
atOob([1, 2, 3]);

function findMiss(xs: number[] | undefined) {
  const v = xs?.find((x) => x > 9);
  console.log(v, typeof v);
}
findMiss([1, 2, 3]);

function findObjMiss(xs: P[] | undefined) {
  const v = xs?.find((p) => p.n > 5);
  console.log(v === undefined, typeof v);
}
findObjMiss([new P(1)]);

function popNum(xs: number[] | undefined) {
  const v = xs?.pop();
  console.log(v, typeof v);
}
popNum([]);
popNum([4]);

function popStr(xs: string[] | undefined) {
  const v = xs?.pop();
  console.log(v, typeof v);
}
popStr([]);
popStr(["a"]);

function popObj(xs: P[] | undefined) {
  const v = xs?.pop();
  console.log(v === undefined, typeof v, v?.n);
}
popObj([]);
popObj([new P(3)]);

function shiftBool(xs: boolean[] | undefined) {
  const v = xs?.shift();
  console.log(v, typeof v);
}
shiftBool([]);
shiftBool([true]);

function drainFor(xs: number[] | undefined) {
  let s = 0;
  for (let i = 0; i < 5; i++) {
    const v = xs?.pop();
    if (v !== undefined) s += v;
  }
  return s;
}
console.log(drainFor([1, 2, 3]), drainFor(undefined));

function drainWhile(xs: number[] | undefined) {
  let s = 0;
  let v = xs?.pop();
  while (v !== undefined) {
    s += v;
    v = xs?.pop();
  }
  return s;
}
console.log(drainWhile([1, 2, 3]), drainWhile(undefined));

function atEach(xs: number[] | undefined) {
  let s = 0;
  for (let i = 0; i < 5; i++) {
    const v = xs?.at(i);
    if (v !== undefined) s += v;
  }
  return s;
}
console.log(atEach([1, 2, 3]), atEach(undefined));

function strAt(s: string | undefined) {
  const v = s?.at(9);
  console.log(v, typeof v);
}
strAt("ab");

function mapMiss(m: Map<string, number> | undefined) {
  const v = m?.get("z");
  console.log(v, typeof v);
}
mapMiss(new Map([["a", 1]]));
