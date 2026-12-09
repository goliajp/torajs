// await of an operand whose type is a promise or null / undefined
const k: number = Date.now() > 0 ? 0 : 1;
function show(tag: string, v: unknown): void {
  console.log(tag, typeof v, v === null, v === undefined, String(v));
}

class FieldU {
  p: Promise<number> | undefined;
  async self(): Promise<number | undefined> {
    return await this.p;
  }
}
class FieldN {
  p: Promise<number> | null = null;
}
class FieldOpt {
  p?: Promise<number>;
}
class FieldBoth {
  p?: Promise<number> | null;
}
interface HasOpt {
  p?: Promise<string>;
}
class Box {
  v = 3;
}

function retU(n: number): Promise<number> | undefined {
  return n > 0 ? Promise.resolve(n) : undefined;
}
function retN(n: number): Promise<number> | null {
  return n > 0 ? Promise.resolve(n) : null;
}

async function viaOptionalParam(p?: Promise<number>): Promise<void> {
  show("opt-param", await p);
}
async function viaNullParam(p: Promise<Box> | null): Promise<void> {
  show("null-param", await p);
}
async function viaGeneric<T>(p: Promise<T> | undefined): Promise<void> {
  show("generic", await p);
}

async function main(): Promise<void> {
  const fu = new FieldU();
  show("field-u", await fu.p);
  show("method-u", await fu.self());
  const fn = new FieldN();
  show("field-n", await fn.p);
  show("opt-field", await new FieldOpt().p);
  const both = new FieldBoth();
  show("both-undef", await both.p);
  if (k === 0) both.p = null;
  show("both-null", await both.p);
  const io: HasOpt = {};
  show("iface-opt", await io.p);
  const p0 = retU(k);
  show("ret-u", await p0);
  const p1 = retN(k);
  show("ret-n", await p1);
  show("call-u", await retU(k));
  const lit = undefined as Promise<number> | undefined;
  show("lit-u", await lit);
  const tern = k > 0 ? Promise.resolve(k) : null;
  show("tern-n", await tern);
  show("coalesce", await (fu.p ?? fn.p));
  await viaOptionalParam();
  await viaNullParam(null);
  await viaGeneric<number>(undefined);
  try {
    show("try", await fu.p);
  } finally {
    console.log("finally");
  }
  // a real promise under the same types
  fu.p = Promise.resolve(1);
  show("field-u real", await fu.p);
  fn.p = Promise.resolve(2);
  show("field-n real", await fn.p);
  both.p = Promise.resolve(3);
  show("both real", await both.p);
  io.p = Promise.resolve("s");
  show("iface-opt real", await io.p);
  await viaNullParam(Promise.resolve(new Box()));
}

async function first(h: FieldU): Promise<void> {
  console.log("a1");
  await h.p;
  console.log("a2");
}
async function second(): Promise<void> {
  console.log("b1");
  await 0;
  console.log("b2");
}

first(new FieldU());
second();
Promise.resolve().then(() => console.log("t1"));
console.log("sync");
main().then(
  () => console.log("end"),
  (e: unknown) => console.log("rejected", String(e)),
);
