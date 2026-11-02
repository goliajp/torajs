// A hot method that never reads `arguments`, beside an unrelated
// class's same-named method that reads argument values: each row
// keeps its own signature.
class Vec {
  x: number;
  y: number;
  constructor(x: number, y: number) {
    this.x = x;
    this.y = y;
  }
  add(o: Vec) {
    return new Vec(this.x + o.x, this.y + o.y);
  }
}
class Log {
  add(m: string) {
    return "log " + arguments.length + " " + m + " " + arguments[1];
  }
}
let v = new Vec(0, 0);
const step = new Vec(1, 2);
for (let i = 0; i < 1000; i++) v = v.add(step);
console.log(v.x, v.y);
const l = new Log();
console.log(l.add("a"));
console.log(l.add("a", "b", "c"));
console.log(v.add(step).x);
