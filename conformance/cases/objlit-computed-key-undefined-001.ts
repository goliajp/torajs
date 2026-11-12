// an object literal stores `undefined` under a computed key as
// `undefined`, not as null and not as the slot's undefined cell: a
// literal, a binding of it, and a parameter typed or inferred to hold
// undefined or null
const sym = Symbol("k");
const u0 = undefined;
const s1 = { [Symbol.species]: u0, [sym]: undefined, ["k" + 1]: undefined };
console.log(typeof s1[Symbol.species], typeof s1[sym], typeof (s1 as any).k1, s1[sym] === null);

function typed(x: undefined | null) {
  const o = { [sym]: x, plain: x };
  console.log(typeof o[sym], o[sym] === undefined, o[sym] === null, typeof o.plain);
}
typed(undefined);
typed(null);

function inferred(ctor) {
  const o = { [Symbol.species]: ctor };
  console.log(o[Symbol.species] === undefined, o[Symbol.species] === null);
}
inferred(undefined);
inferred(null);

function species(ctor) {
  var re = /\w/g;
  re.constructor = { [Symbol.species]: ctor };
  const out: string[] = [];
  for (const m of re[Symbol.matchAll]("a*b")) out.push(m[0] + m.index);
  console.log(out.join(","));
}
species(undefined);
species(null);

function opt(o?: { n: number }) {
  const r: any = { [sym]: o };
  console.log(typeof r[sym]);
}
opt();
opt({ n: 1 });
