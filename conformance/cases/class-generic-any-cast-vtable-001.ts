class Box<T> {
  v: T;
  constructor(v: T) { this.v = v; }
  get(): T { return this.v; }
}
class Loud<T> extends Box<T> {
  get(): T { console.log("loud"); return this.v; }
}
function make(): any { return new Box<number>(1.5); }
const sb: Box<number> = new Box<number>(2.5);
console.log(sb.get());
const ss: Box<string> = new Loud<string>("zz");
console.log(ss.get().length);
const b: Box<string> = make();
console.log(b.v);
const g = b.get();
console.log(g.length);
console.log(g + "!");
try {
  console.log(g.toUpperCase());
} catch (e) {
  console.log("caught", e instanceof TypeError);
}
