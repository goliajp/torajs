// Same-named block-scoped bindings in one function are separate
// bindings: each keeps the width its own writes need.

function sibling(n: number): number {
  let s = 0;
  {
    let i = 0;
    while (i < n) {
      s += i;
      i++;
    }
  }
  {
    let i = 0.5;
    s += i;
  }
  return s;
}
console.log(sibling(10));

function loops(n: number): number {
  let s = 0;
  for (let i = 0; i < n; i++) s += i;
  for (let i = 0.25; i < 2; i += 0.5) s += i;
  for (let i = n; i > 0; i -= 3) s += i * 2;
  return s;
}
console.log(loops(10));

function nested(n: number): string {
  const out: string[] = [];
  for (let k = 0; k < n; k++) {
    let x = k * 3;
    if (k % 2 === 0) {
      let x = k / 4;
      out.push(String(x));
    }
    out.push(String(x));
  }
  return out.join(",");
}
console.log(nested(5));

function laterWide(n: number): number {
  let t = 0;
  {
    let v = 7;
    v = v * n;
    t += v;
  }
  {
    let v = 1;
    v = v / 3;
    t += v;
  }
  {
    let v = 2;
    v += n;
    t += v;
  }
  return t;
}
console.log(laterWide(4));

function cases(sel: number): number {
  switch (sel) {
    case 0: {
      let r = 10;
      return r * 2;
    }
    case 1: {
      let r = 1.5;
      return r * 2;
    }
    default: {
      let r = sel;
      return r + 0.25;
    }
  }
}
console.log(cases(0), cases(1), cases(5));

function guarded(n: number): number {
  let acc = 0;
  try {
    let q = n * 2;
    acc += q;
    if (n > 100) throw new Error("big");
  } catch (e) {
    let q = 0.5;
    acc += q;
  } finally {
    let q = 3;
    acc += q;
  }
  try {
    let q = n / 8;
    acc += q;
    if (n > 1) throw new Error("x");
  } catch (e) {
    let q = 2;
    acc += q;
  }
  return acc;
}
console.log(guarded(5), guarded(200));

function forOf(ints: number[], floats: number[]): number {
  let s = 0;
  for (const v of ints) s += v;
  for (const v of floats) s += v;
  for (const v of ints) s += v * 2;
  return s;
}
console.log(forOf([1, 2, 3], [0.5, 0.25]));

function big(n: number): number {
  let s = 0;
  {
    let i = 2 ** 52;
    s += i + n;
  }
  {
    let i = 1;
    for (let k = 0; k < 60; k++) i = i * 2;
    s += i;
  }
  return s;
}
console.log(big(3));
