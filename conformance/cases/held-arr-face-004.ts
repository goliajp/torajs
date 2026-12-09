// a method called on an element of an array binding that holds an
// `any` value, which the declared element type has
const c: string[] = JSON.parse('["ab","cd"]');
console.log(c[0].length);
console.log(c[0].toUpperCase(), c[1].slice(1));
function code(i: number): number { return c[i].charCodeAt(0); }
console.log(code(0), code(1));

type F = (x: number) => number;
const t0: any = [(x: number) => x + 1, (x: number) => x * 2];
const fs: F[] = t0;
console.log(fs[0].call(null, 1), fs[1].apply(null, [4]));
const bound = fs[0].bind(null);
console.log(bound(9));

const m: string[][] = JSON.parse('[["a"],["b"]]');
m[0].push("x");
console.log(m[0].length, m[0].join(","));

function g(i: number): void {
  const e: string[] = JSON.parse('["ab","cd"]');
  console.log(e[i].toUpperCase(), e[i].indexOf("b"));
}
g(0);
