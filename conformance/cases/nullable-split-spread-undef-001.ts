// a spread into constructors that take their parameters off the spread
// list: pointer parameters passed undefined or null, or left past its end
class R {
  tag: string;
  constructor(a?: number[] | null, m?: Map<string, number> | null, ...rest: number[]) {
    this.tag = (a === null ? "null" : a === undefined ? "undef" : "a" + a.length) + "/" +
      (m === null ? "null" : m === undefined ? "undef" : "m" + m.size) + "/" + rest.length
  }
}
class A {
  tag: string;
  constructor(a?: number[] | null, m?: Map<string, number> | null) {
    this.tag = (a === null ? "null" : a === undefined ? "undef" : "a" + a.length) + "/" +
      (m === null ? "null" : m === undefined ? "undef" : "m" + m.size) + "/" + arguments.length
  }
}
const u: any[] = [undefined, undefined];
const n: any[] = [null, null];
const e: any[] = [];
const mixed: any[] = [[1], undefined, 7];
console.log(new R(...u).tag, new R(...n).tag, new R(...e).tag, new R(...mixed).tag);
console.log(new A(...u).tag, new A(...n).tag, new A(...e).tag, new A(...mixed).tag);
