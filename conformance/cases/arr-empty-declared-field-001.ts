// An empty array literal in an object literal's field of a declared
// number[] type is allocated in that field's own layout, at every
// position the object literal is written; each case then stores into
// the array through the typed field and prints the object.
type H = { xs: number[] };
type P = { id: number; xs: number[] };
interface I {
  xs: number[];
}

function letAnnotated(): void {
  const h: H = { xs: [] };
  h.xs.push(1);
  console.log(h);
}

function arrayCtor(): void {
  const h: H = { xs: new Array<number>() };
  h.xs.push(1);
  console.log(h);
}

function take(h: H): H {
  h.xs.push(1);
  return h;
}

function callArg(): void {
  console.log(take({ xs: [] }));
}

function mk(): H {
  return { xs: [] };
}

function returned(): void {
  const h = mk();
  h.xs.push(1);
  console.log(h);
}

function nested(): void {
  const o: { h: H } = { h: { xs: [] } };
  o.h.xs.push(1);
  console.log(o);
}

function inArray(): void {
  const hs: H[] = [{ xs: [] }];
  hs[0].xs.push(1);
  console.log(hs);
}

function spreadEmpty(): void {
  const h: H = { ...{}, xs: [] };
  h.xs.push(1);
  console.log(h);
}

function spreadBase(): void {
  const base = { id: 1 };
  const h: P = { ...base, xs: [] };
  h.xs.push(1);
  console.log(h);
}

function spreadTyped(): void {
  const tb: H = { xs: [9] };
  const h: H = { ...tb, xs: [] };
  h.xs.push(1);
  console.log(h, tb);
}

function spreadLiteral(): void {
  const h: H = { ...{ xs: [9] }, xs: [] };
  h.xs.push(1);
  console.log(h);
}

function satisfiesForm(): void {
  const h: H = { xs: [] } satisfies H;
  h.xs.push(1);
  console.log(h);
}

function optionalField(): void {
  const h: { xs?: number[] } = { xs: [] };
  h.xs!.push(1);
  console.log(h);
}

function undefinedUnion(): void {
  const h: { xs: number[] | undefined } = { xs: [] };
  h.xs!.push(1);
  console.log(h);
}

function nestedRows(): void {
  const o: { rows: number[][] } = { rows: [[]] };
  o.rows[0].push(1);
  console.log(o);
}

function gen<T>(v: T): { xs: T[] } {
  const o: { xs: T[] } = { xs: [] };
  o.xs.push(v);
  return o;
}

function fieldAssign(): void {
  const w: { h: H } = { h: { xs: [9] } };
  w.h = { xs: [] };
  w.h.xs.push(1);
  console.log(w);
}

class K {
  h: H = { xs: [] };
}

function classField(): void {
  const k = new K();
  k.h.xs.push(1);
  console.log(k);
}

function viaInterface(): void {
  const i: I = { xs: [] };
  i.xs.push(1);
  console.log(i);
}

function reassigned(): void {
  let h: H = { xs: [9] };
  h = { xs: [] };
  h.xs.push(1);
  console.log(h);
}

function reassignedWithId(): void {
  let x: P = { id: 1, xs: [] };
  x = { id: 5, xs: [] };
  x.xs.push(2);
  console.log(x.id, x);
}

letAnnotated();
arrayCtor();
callArg();
returned();
nested();
inArray();
spreadEmpty();
spreadBase();
spreadTyped();
spreadLiteral();
satisfiesForm();
optionalField();
undefinedUnion();
nestedRows();
console.log(gen<number>(1));
fieldAssign();
classField();
viaInterface();
reassigned();
reassignedWithId();
