// Instances of a class that holds another class's string field at
// another offset, kept in an array and a field of the other class's
// type, are released by their own layout when those die, many times
// over; a cast of one read back through a binding of the outer type
// keeps the instance itself.
class N {
  name: string = "n";
  x = 1;
  tag(): string {
    return this.name + this.x;
  }
}
class P {
  x = 2;
  k = 5;
  name: string = "p";
  tag(): string {
    return this.name + ":" + this.x;
  }
}
class H {
  n: N = new N();
  w = 0;
}
class HP {
  w = 1;
  n: P = new P();
}
function once(i: number): string {
  const a: N[] = [new N(), new P()];
  const h = new H();
  h.n = new P();
  h.n.name = "q" + i;
  let s = "";
  for (const e of a) s += e.tag() + e.name;
  return s + h.n.tag();
}
let out = "";
for (let i = 0; i < 20000; i++) out = once(i);
console.log(out);
const hp = new HP();
const held: H = hp;
const inner = held.n;
inner.name = "r";
console.log(inner.tag(), hp.n.tag(), hp.n === inner);
