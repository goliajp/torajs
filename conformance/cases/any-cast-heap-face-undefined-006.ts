// a value asserted out of `any` into an object type, or an array of
// them, reaches a binding or a return of that type: a parsed plain
// object reads its fields by name, and an `undefined` stays undefined
interface Foo {
  v: number;
}
class Pt {
  constructor(public x: number) {}
}
const n = process.argv.length > 100 ? 0 : 4;
// an int-only literal of the same shape narrows the layout's field
const src: { v: number }[] = [];
for (let i = 0; i < n; i++) src.push({ v: i });
const s = JSON.stringify(src);
const data: Foo[] = JSON.parse(s) as Foo[];
const bare = JSON.parse(s) as Foo[];
const one = JSON.parse('{"v":2.5}') as Foo;
const pt = JSON.parse('{"x":7}') as Pt;
function sum(xs: Foo[]): number {
  let t = 0;
  for (let i = 0; i < xs.length; i++) t += xs[i].v;
  return t;
}
function reads(): void {
  console.log(sum(data), sum(bare), data[1].v, bare[3].v, one.v, pt.x);
  let t = 0;
  for (let r = 0; r < 3; r++) for (let i = 0; i < data.length; i++) t += data[i].v;
  console.log(t);
}
reads();
function local(): void {
  const l: Foo[] = JSON.parse(s) as Foo[];
  const o: Foo = JSON.parse('{"v":-1}') as Foo;
  console.log(sum(l), l[2].v, o.v);
}
local();

const u: any = process.argv.length > 100 ? { v: 1 } : undefined;
const nul: any = process.argv.length > 100 ? { v: 1 } : null;
function retFoo(): Foo {
  return u as Foo;
}
function retFoos(): Foo[] {
  return u as Foo[];
}
function retNull(): Foo {
  return nul as Foo;
}
function parsed(): Foo[] {
  return JSON.parse(s) as Foo[];
}
const r = retFoo();
const rs = retFoos();
const rn = retNull();
console.log(r === undefined, typeof r, rs === undefined, typeof rs, rn === null);
console.log(sum(parsed()), parsed()[3].v);
const fresh = (process.argv.length > 100 ? JSON.parse(s) : undefined) as Foo[];
console.log(fresh === undefined, typeof fresh, fresh ?? "none");
// reading a field off the undefined the assertion kept is the TypeError
// a member read of undefined raises
const one2 = (process.argv.length > 100 ? JSON.parse('{"v":8}') : undefined) as Foo;
try {
  console.log(retFoo().v);
} catch (e) {
  console.log(e instanceof TypeError);
}
try {
  console.log(one2.v);
} catch (e) {
  console.log(e instanceof TypeError);
}
