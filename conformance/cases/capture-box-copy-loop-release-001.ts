// Boxes of written numbers released inside loops and outside them: a
// closure that dies before its loop iteration ends, so the frame's
// release in the loop body frees the box; the same in a generator and
// in an async function, whose loops run across suspensions; and a box
// released once, outside every loop.

function inLoop(n: number): number {
  let total = 0;
  for (let i = 0; i < n; i++) {
    let c = i;
    let f = () => {
      c += 10;
      return c;
    };
    total += f();
    f = () => 0;
    total += c + f();
  }
  return total;
}

function* counted(n: number): Generator<number> {
  for (let i = 0; i < n; i++) {
    let c = i;
    const bump = () => {
      c *= 3;
      return c;
    };
    yield bump();
  }
}

async function summed(n: number): Promise<number> {
  let total = 0;
  for (let i = 0; i < n; i++) {
    let c = i;
    const add = () => {
      c += 1;
      return c;
    };
    total += await Promise.resolve(add());
    total += c;
  }
  return total;
}

function once(k: number): number {
  let n = k;
  const g = () => {
    n *= 2;
    return n;
  };
  return g() + n;
}

console.log(inLoop(5));
console.log(inLoop(100000));
let s = 0;
for (const v of counted(6)) s += v;
console.log(s);
console.log(once(3));
summed(4).then((t) => console.log(t));
