// An any value stored into one class's string / boolean field is kept as
// it is; a same-named field of another class keeps its typed reads and
// stores, unless a value of that class type can hold the first class's
// instance.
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
  constructor(s: string, f: boolean) {
    this.name = s;
    this.flag = f;
  }
}
function readB(b: B): string {
  return b.name + ":" + b.flag;
}
const v: any = JSON.parse("5");
const f: any = JSON.parse("false");
const a = new A(v, f);
const b = new B("b" + process.argv.length, true);
console.log(readB(b), a.name, a.flag, typeof a.name, typeof a.flag);
b.name = "c";
b.flag = false;
console.log(readB(b), b.name.length);
const y: B = new A(8, null);
console.log(y.name, y.flag, typeof y.name, readB(y));
y.name = "z";
console.log(y.name, typeof y.name, readB(y));
