class Box<T> {
  v: T;
  constructor(v: T) { this.v = v; }
  get(): T { return this.v; }
  set(x: T): void { this.v = x; }
}
class Sub<T> extends Box<T> {
  get(): T { return this.v; }
  set(x: T): void { this.v = x; }
}
const ss: Box<string>[] = [new Box<string>("hi"), new Sub<string>("ho")];
const bs: Box<boolean>[] = [new Box<boolean>(true), new Sub<boolean>(false)];
const ys: Box<any>[] = [ss[0], ss[1], bs[0], bs[1]];
for (const y of ys) console.log(y.get(), typeof y.get());
ys[0].set("a");
ys[1].set("b");
ys[2].set(false);
ys[3].set(true);
for (const x of ss) console.log(x.get(), x.v);
for (const x of bs) console.log(x.get(), x.v);
const as: Box<any>[] = [new Box<any>("k"), new Sub<any>("l"), new Box<any>(true), new Sub<any>(false)];
const ts: Box<string>[] = [as[0], as[1]];
const us: Box<boolean>[] = [as[2], as[3]];
for (const t of ts) console.log(t.get(), typeof t.get());
for (const u of us) console.log(u.get(), typeof u.get());
ts[0].set("m");
ts[1].set("n");
us[0].set(false);
us[1].set(true);
for (const a of as) console.log(a.get(), a.v);
