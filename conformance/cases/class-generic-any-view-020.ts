// A member of a generic view read, written or called two calls below
// the try that catches its TypeError: the access goes by name, and the
// checked cast bringing its answer back throws for a value the view's
// type cannot hold, so every caller on the way checks for it. bun keeps
// the value as it is (an annotation does nothing at run time), so this
// case is checked against its .expected (RFC 20260922).
class Box<T> {
  v: T;
  constructor(v: T) { this.v = v; }
  get(): T { return this.v; }
  get val(): T { return this.v; }
  set val(x: T) { this.v = x; }
}
class Sub<T> extends Box<T> {
  get(): T { return this.v; }
  get val(): T { return this.v; }
  set val(x: T) { this.v = x; }
}
function field(b: Box<number>): string { return `${b.v + 1}`; }
function call(b: Box<number>): string { return `${b.get() + 1}`; }
function getter(b: Box<number>): string { return `${b.val + 1}`; }
function mid(k: number, b: Box<number>): string {
  if (k == 0) return field(b) + "!";
  if (k == 1) return call(b) + "!";
  return getter(b) + "!";
}
function outer(k: number, b: Box<number>): string {
  try {
    return "ok " + mid(k, b);
  } catch (e) {
    return (e as Error).constructor.name + " " + (e as Error).message;
  }
}
const xs: Box<any>[] = [new Box<any>("s"), new Sub<any>("t"), new Sub<any>(2.5)];
const ws: Box<number>[] = xs;
const ns: Box<number>[] = [new Box<number>(1.5), new Sub<number>(0.5)];
for (let k = 0; k < 3; k++) {
  for (const b of ns) console.log(k, outer(k, b));
  for (const w of ws) console.log(k, outer(k, w));
}
console.log("after");
