// A top-level binding holding a generic class instance, read from a
// named function: annotated or not, with explicit or inferred type
// arguments, a nested generic as the type argument, reassigned and
// written through from a function, exported, and an injected generic
// class (ReadableStream and its reader).
export class Box<T> {
  constructor(public v: T) {}
}

export const b = new Box<number>(3);
const c: Box<string> = new Box("s");
const d = new Box("u");
const n = new Box(new Box<number>(5));
const n2: Box<Box<string>> = new Box(new Box("z"));
let r = new Box<number>(1);
let r2: Box<number> = new Box(10);
const w = new Box<number>(100);
const stream = new ReadableStream<string>({
  start(ctl) {
    ctl.enqueue("chunk");
    ctl.close();
  },
});
const reader = stream.getReader();

function plain(): string {
  return b.v + ":" + c.v + ":" + d.v;
}
function nested(): string {
  return n.v.v + ":" + n2.v.v;
}
function rebind(): void {
  r = new Box<number>(7);
  r2 = new Box(20);
}
function writeThrough(): void {
  w.v = w.v + 1;
}
function readBack(): number {
  return r.v + r2.v + w.v;
}
export function exported(): number {
  return b.v * 2;
}
async function drain(): Promise<void> {
  const first = await reader.read();
  const second = await reader.read();
  console.log(first.value, first.done, second.done);
}

console.log(plain());
console.log(nested());
console.log(readBack());
rebind();
writeThrough();
writeThrough();
console.log(readBack(), r.v, r2.v, w.v);
console.log(exported());
drain();
