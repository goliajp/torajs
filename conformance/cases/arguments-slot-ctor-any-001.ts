// A constructor reading `arguments` values, constructed directly, with
// `any` arguments, and through a class reference held as `any`: each
// `new` sees the values it passed.
class C {
  s: string;
  constructor(a: number, b?: number) {
    this.s = arguments.length + ":" + a + ":" + b + ":" + arguments[2];
  }
}
const x: any = 5;
const y: any = "y";
const K: any = C;
console.log(new C(1).s);
console.log(new C(1, 2).s);
console.log(new C(x, y).s);
console.log(new K(1, 2, 3).s);
console.log(new K(x).s);
const ks: any[] = [C];
console.log(new ks[0](8, 9, 10, 11).s);
function make(k: any, ...rest: any[]) {
  return new k(...rest);
}
console.log(make(C, 4, 5, 6).s);
console.log(new K("s", 2, 3).s);
console.log(new K(1, "t", 9).s);
