// A parent method reached through `super.m(...)` reads the argument
// values the super call wrote, whatever count each call wrote.
class Base {
  m(a: number) {
    let s = "" + arguments.length;
    for (let i = 0; i < arguments.length; i++) s += ":" + arguments[i];
    return s + " a=" + a;
  }
}
class Sub extends Base {
  run(x: number) {
    return super.m(x) + " | " + super.m(x, x * 2, x * 3);
  }
}
const s = new Sub();
console.log(s.run(2));
console.log(s.run(7));
