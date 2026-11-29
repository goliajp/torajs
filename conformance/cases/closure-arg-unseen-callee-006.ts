// a function argument of another face handed to the bare pointer a
// function declared to return a function type answers: the call
// reaches the declaration through its fn object

type Op = (n: number, f: (x: number) => number) => number;

function ap(n: number, f: (x: number) => number): number {
  return f(n) + f(n + 1);
}

function mk(): Op {
  return ap;
}
console.log(mk()(1, (x) => x + 1));

function mu(): Op | undefined {
  return ap;
}
console.log(mu()?.(1, (x) => x + 1));

function mw(c: boolean): ((n: number, f: (x: number) => number) => number) | null {
  return c ? ap : null;
}
console.log(mw(true)?.(1, (x) => x + 1), mw(false)?.(1, (x) => x + 1));

const m = mk();
console.log(m(2, (x) => x * 3));
