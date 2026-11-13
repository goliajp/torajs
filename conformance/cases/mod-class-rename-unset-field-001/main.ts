import { mkB } from "./lib";
class B {
  n: number;
  s: string;
  constructor() {
    console.log("main", this.n, this.s);
    this.n = 2;
    this.s = "own";
  }
}
const b = new B();
console.log(mkB(), b.n + ":" + b.s);
