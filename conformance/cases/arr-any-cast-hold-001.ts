// An `as T[]` assertion out of `any` converts nothing: a binding it
// initializes holds whatever the value is (an object that is no array,
// a string, null, undefined, an array), and a return or assignment of an
// array type fed `null` or `undefined` keeps that value.
const pick = process.argv.length > 100 ? 1 : 0;
const vals: any[] = [{ n: 1, length: 9 }, "str", null, undefined, [4, 5]];

function show(tag: string, a: number[]): void {
  console.log(tag, a === undefined, a === null, typeof a, a?.length, Array.isArray(a));
}

for (let i = 0; i < vals.length; i++) {
  const v: any = vals[i + pick];
  const c = v as number[];
  let l = v as number[];
  const w: number[] = v as number[];
  show("const", c);
  show("let", l);
  show("ann", w);
  l = [7];
  console.log("let after", l.length, l[0]);
}

const top: any = vals[1 + pick];
const topArr = top as string[];
function readsTop(): string {
  return typeof topArr + ":" + topArr.length;
}
console.log(readsTop());

const u: any = vals[3 + pick];
const nul: any = vals[2 + pick];
function retAs(): number[] {
  return u as number[];
}
function retPlain(r: any): number[] {
  return r;
}
function retNull(): string[] {
  return nul as string[];
}
show("retAs", retAs());
show("retPlain undef", retPlain(u));
show("retPlain null", retPlain(nul));
console.log("retNull", retNull() === null, typeof retNull());
show("retPlain arr", retPlain(vals[4 + pick]));

let s: string[] = ["a"];
const shared: any = "x,y".split(",");
s = shared;
s = u;
console.log("assign", s === undefined, typeof s);
s = nul;
console.log("assign null", s === null);
s = shared;
console.log("assign arr", s === shared, s.length);
