// A generator typed with an optional element yields `undefined` as
// `undefined`, read typed, through `next()` and through `any`.
function show(v: any): string {
  return v === undefined ? "undef" : v === null ? "null" : String(v);
}
function* g(): Generator<number | undefined | null> {
  yield undefined;
  yield null;
  yield 5;
}
const out: string[] = [];
for (const v of g()) out.push(show(v));
console.log(out.join(","));
function* r(): Generator<number | undefined | null, number | undefined | null> {
  yield undefined;
  return undefined;
}
const it = r();
const a = it.next();
const b = it.next();
console.log(show(a.value), show(b.value), b.done);
const ia: any = g();
const x = ia.next();
const y = ia.next();
const z = ia.next();
console.log(show(x.value), show(y.value), show(z.value));
function* gs(): Generator<string | undefined> {
  yield undefined;
  yield "a";
}
function* gn(): Generator<number | undefined> {
  yield undefined;
  yield 2;
}
type O = { x: number };
function* go(): Generator<O | undefined> {
  yield undefined;
  yield { x: 1 };
}
const forms: string[] = [];
for (const v of gs()) forms.push(show(v));
for (const v of gn()) forms.push(show(v));
for (const v of go()) forms.push(v === undefined ? "undef" : String(v.x));
console.log(forms.join(","));
