// a function's signature read from outside it: a type its body declares
// does not take the meaning of an outer type of the same name, whether
// that type moves out of the body or stays in place reading a query

type U = string;
const seed: number = 2;

function p(): typeof r {
  type U = number;
  const r: U = 1.5;
  return r;
}
const p2: typeof p = p;
console.log(p2() + 1);

function f(cb: typeof g): number {
  type U = number;
  function g(k: U): U {
    return k * 2;
  }
  return cb(3) + 1;
}
const f2: typeof f = f;
console.log(f2((k: number) => k + 0.5));

function pw(): typeof r {
  type U = typeof seed;
  const r: U = 1.5;
  return r;
}
const pw2: typeof pw = pw;
console.log(pw2() + 1);

function fw(cb: typeof g): number {
  type U = typeof seed;
  function g(k: U): U {
    return k * seed;
  }
  return cb(3) + 1;
}
const fw2: typeof fw = fw;
console.log(fw2((k: number) => k + 0.25));

const s: U = "u";
console.log(s + 1);
