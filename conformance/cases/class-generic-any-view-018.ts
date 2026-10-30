// An overridden accessor pair read and written through a generic view
// that may hold an instance answering another type: the read is the
// any lane's [[Get]] on the instance the view holds, the write its
// [[Set]]. A value the view's type cannot hold is a TypeError at the
// read (RFC 20260922: an annotated slot holds what its annotation says);
// bun keeps whatever the getter returned, so this case is checked
// against its .expected.
class Box<T> {
  v: T;
  constructor(v: T) { this.v = v; }
  get val(): T { return this.v; }
  set val(x: T) { this.v = x; }
}
class Sub<T> extends Box<T> {
  get val(): T { return this.v; }
  set val(x: T) { this.v = x; }
}
const n = new Sub<number>(1.5);
const ns: Box<number>[] = [new Box<number>(0.5), n];
const ys: Box<any>[] = [new Box<any>("k"), new Sub<any>(true), ns[0], ns[1]];
for (const y of ys) console.log(y.val, typeof y.val);
ys[3].val = 7.5;
ys[2].val = 8.5;
console.log(n.val, n.v, ns[0].val, ns[0].v);
const bs: Box<boolean>[] = [new Box<boolean>(true), new Sub<boolean>(false)];
const zs: Box<any>[] = bs;
const back: Box<boolean>[] = [ys[1], bs[1]];
zs[1].val = true;
back[0].val = false;
console.log(bs[1].val, ys[1].val, back[0].val, back[1].val);
const as: Box<any>[] = [new Sub<any>("s"), new Sub<any>(2.5)];
const ws: Box<number>[] = as;
for (const w of ws) {
  try {
    console.log("read", w.val + 1);
  } catch (e) {
    console.log((e as Error).constructor.name, (e as Error).message);
  }
}
ws[0].val = 3.5;
console.log(ws[0].val, as[0].val, typeof as[0].val);
