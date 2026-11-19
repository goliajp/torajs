// A field initializer runs in the class body's scope: a constructor
// parameter of the same name does not reach it.
const n = 1;
class M extends Map<number, number> {
  x = n;
  constructor(n: string) {
    super();
    console.log("param", n);
  }
}
console.log(new M("p").x);

const label = "outer";
class A extends Array<number> {
  tag = label;
}
console.log(new A().tag);
