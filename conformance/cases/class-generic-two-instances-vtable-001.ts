// Two instances of one generic chain fill the same vtable slot with
// bodies of different machine shapes: `Box<number>.get` answers a
// float, `Box<string>.get` a pointer. No receiver holds both, so each
// instance is its own slot population.
class Box<T> {
  v: T;
  constructor(v: T) { this.v = v; }
  get(): T { return this.v; }
}
class Loud<T> extends Box<T> {
  get(): T { console.log("loud"); return this.v; }
}
function nums(xs: Box<number>[]): void { for (const x of xs) console.log(x.get()); }
function strs(xs: Box<string>[]): void { for (const x of xs) console.log(x.get()); }
nums([new Box<number>(1.5), new Loud<number>(2.5)]);
strs([new Box<string>("a"), new Loud<string>("b")]);
