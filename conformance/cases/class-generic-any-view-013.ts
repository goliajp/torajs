class Id<T> {
  name(): string { return "id"; }
  id(x: T): T { return this.name() === "" ? x : x; }
  twice(x: T): T { return this.id(this.id(x)); }
}
class Id2<T> extends Id<T> {
  name(): string { return "id2"; }
  id(x: T): T { return this.name() === "" ? x : x; }
}
const ns: Id<number>[] = [new Id<number>(), new Id2<number>()];
const ys: Id<any>[] = [ns[0], ns[1]];
for (const y of ys) console.log(y.id(2.5), y.twice(3.5), y.name());
const as: Id<any>[] = [new Id<any>(), new Id2<any>()];
const ws: Id<number>[] = [as[0], as[1]];
for (const w of ws) console.log(w.id(4.5), w.twice(5.5), w.name());
for (const a of as) console.log(a.id("s"), a.twice("t"));
