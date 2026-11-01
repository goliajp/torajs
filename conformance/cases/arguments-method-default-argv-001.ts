// A class method with default parameters that reads `arguments`
// values sees the arguments the call wrote — through direct calls of
// different sizes, `super.m(...)`, and a method value — while its
// parameters still take their defaults.
class Pair {
  pick(a: number = 10, b: number = 20) {
    return arguments.length + " " + arguments[0] + " " + arguments[1] + " " + a + " " + b;
  }
}
const p = new Pair();
console.log(p.pick());
console.log(p.pick(1));
console.log(p.pick(1, 2));
console.log(p.pick(1, 2, 3));

class Base {
  tag(a: number = 10) {
    return arguments.length + " " + arguments[0] + " " + a;
  }
}
class Sub extends Base {
  via(x: number) {
    return super.tag() + " | " + super.tag(x) + " | " + super.tag(x, x + 1);
  }
}
const s = new Sub();
console.log(s.via(7));
console.log(s.tag(), "/", new Base().tag(4, 5));

class Plain {
  first(a: number) {
    return arguments.length + " " + arguments[1] + " " + a;
  }
}
const q = new Plain();
console.log(q.first(1), "/", q.first(4, 5));

class Val {
  read(a: number = 3) {
    return arguments.length + " " + arguments[0] + " " + a;
  }
}
const v = new Val();
const r: any = v.read;
console.log(r.call(v), "/", r.call(v, 6, 8));
