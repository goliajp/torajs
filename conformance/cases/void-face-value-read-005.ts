// A cast moves no function: a `=> void` slot's closure literal cast
// into an element, a field or a union member of a face whose calls
// read a return still answers its value.
class C {
  f: () => number[] = () => [0];
  next: C | undefined = undefined;
}
type P = { f: () => number[] };

function inArray(cb: () => void) {
  const fs = [cb] as (() => number[])[];
  console.log(fs[0]());
}
function throughUnknown(cb: () => void) {
  const fs = [cb] as unknown as (() => number[])[];
  console.log(fs[0]());
}
function inUnion(cb: () => void) {
  console.log((cb as (() => number[]) | undefined)!());
}
function inClass(cb: () => void) {
  const c = { f: cb } as unknown as C;
  console.log(c.f(), c.next);
}
function inStruct(cb: () => void) {
  const p = { f: cb } as P;
  console.log(p.f());
}
function inAnyArray(cb: () => void) {
  const a: any = [cb];
  const gs = a as (() => number[])[];
  console.log(gs[0]());
}
function inTuple(cb: () => void) {
  const t = [cb, 1] as [() => number[], number];
  console.log(t[0](), t[1]);
}

inArray(() => [1]);
throughUnknown(() => [1]);
inUnion(() => [1]);
inClass(() => [1]);
inStruct(() => [1]);
inAnyArray(() => [1]);
inTuple(() => [1]);
const own = [() => [3]] as (() => number[])[];
console.log(own[0]());
for (let i = 0; i < 3; i++) inArray(() => ["s" + i]);
