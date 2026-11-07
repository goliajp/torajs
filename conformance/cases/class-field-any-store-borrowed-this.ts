// A method of one class called with another class's instance as `this`
// reads the any value stored into that instance's same-named field as it
// is.
class A {
  name: string;
  flag: boolean;
  constructor(v: any, f: any) {
    this.name = v;
    this.flag = f;
  }
}
class B {
  name: string;
  flag: boolean;
  constructor() {
    this.name = "b";
    this.flag = true;
  }
  get(): string {
    return this.name;
  }
  both(): string {
    return this.name + "/" + this.flag;
  }
}
const v: any = JSON.parse("5");
const f: any = JSON.parse("0");
const a = new A(v, f);
const got = B.prototype.get.call(a);
console.log(got, typeof got);
console.log(B.prototype.both.call(a));
console.log(B.prototype.both.apply(a, []));
const bound = B.prototype.get.bind(a);
console.log(bound(), typeof bound());
console.log(new B().get(), new B().both());
