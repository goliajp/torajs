// a function value whose parameter admits more nullish members than the
// face it is handed to passes, or whose return admits fewer than the
// face reads, fits that face
type Nd = { n: number };

function mu(flag: boolean): Nd | undefined {
  return flag ? { n: 3 } : undefined;
}
function mn(flag: boolean): Nd | null {
  return flag ? { n: 4 } : null;
}
function wide(x: Nd | null | undefined): number {
  if (x === null) return -1;
  if (x === undefined) return -2;
  return x.n;
}
function retNull(): Nd | null {
  return null;
}
function retUndef(): Nd | undefined {
  return undefined;
}

const v: Nd | undefined = mu(true);
const w: Nd | undefined = mu(false);
console.log([v, w].map(wide).join(","));

const nv: Nd | null = mn(false);
[nv, mn(true)].forEach((x: Nd | null | undefined) => console.log(wide(x)));

const asVar: (x: Nd | undefined) => number = wide;
console.log(asVar(w), asVar(v));

function app(cb: (x: Nd | null) => number, x: Nd | null): number {
  return cb(x);
}
console.log(app(wide, nv), app(wide, mn(true)));

let reassigned: (x: Nd | null) => number = (x: Nd | null) => (x === null ? 0 : x.n);
console.log(reassigned(null));
reassigned = wide;
console.log(reassigned(null));

const readsAll: () => Nd | null | undefined = retNull;
console.log(readsAll() === null, readsAll() === undefined);

function take(cb: () => Nd | null | undefined): string {
  const r = cb();
  return r === null ? "null" : r === undefined ? "undefined" : String(r.n);
}
console.log(take(retUndef), take(retNull), take((): Nd | null => ({ n: 9 })));

const held: (Nd | undefined)[] = [v, mu(true)];
console.log(held.flatMap((x: Nd | null | undefined) => [wide(x), 0]).join(","));
console.log(held.reduce((a: number, x: Nd | null | undefined) => a + wide(x), 0));

type Reader = { read(x: Nd | null | undefined): number };
const narrowReader: Reader = {
  read(x: Nd | undefined): number {
    return x === undefined ? -2 : x.n;
  },
};
console.log(narrowReader.read(undefined), narrowReader.read(v));

type Sink = { put(x: Nd | undefined): number };
class WideSink implements Sink {
  put(x: Nd | null | undefined): number {
    return wide(x);
  }
}
const sink: Sink = new WideSink();
console.log(sink.put(undefined), sink.put(v));
