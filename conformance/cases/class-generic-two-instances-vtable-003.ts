class Other {
  get(): string { return "other"; }
}
class Box<T> {
  v: T;
  constructor(v: T) { this.v = v; }
  get(): T { return this.v; }
}
class Loud<T> extends Box<T> {
  get(): T { console.log("loud"); return this.v; }
}
console.log(new Other().get());
const xs: Box<number>[] = [new Box<number>(1.5), new Loud<number>(2), new Box<number>(3)];
for (const x of xs) console.log(x.get() + 1);
const ss: Box<string>[] = [new Box<string>("s"), new Loud<string>("t")];
for (const x of ss) console.log(x.get().length, x.get());
