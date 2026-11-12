// Object.setPrototypeOf on a class prototype: the instance's inherited
// method now comes from the new parent (§10.1.8.1 walks the chain the
// prototype holds now).
class Base {
  hello() {
    return "base";
  }
}
class C extends Base {
  own() {
    return "own";
  }
}
const X = {
  hello() {
    return "x";
  },
};
const c = new C();
console.log(c.hello(), c.own());
Object.setPrototypeOf(C.prototype, X);
console.log(c.hello(), c.own(), (c as any).hello());
console.log(new C().hello());
