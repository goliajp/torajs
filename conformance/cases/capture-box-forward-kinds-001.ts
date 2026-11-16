// A function declared before a let that it reads and writes takes the
// binding's capture box before the declaration has run, so the box
// opens before the value it will hold is known. The declaration then
// fills it with a number, a boolean, an object, an `any` value or a
// substring view; each kind must be released as what it is, through
// collections, early exits before the declaration, and a call that
// writes the binding before the declaration ran (which throws, and is
// caught without a trace in the output).

type Ev = { id: number; cbs: (() => number)[] };

const spare: Ev = { id: -1, cbs: [] };

function make(id: number, cbs: (() => number)[]): Ev {
  return { id: id, cbs: cbs };
}

function ints(k: number): number {
  bump();
  let x = k;
  bump();
  function bump() {
    try {
      x = x + 1;
    } catch (e) {}
  }
  return x;
}

function flags(k: number): boolean {
  flip();
  let x = k % 2 === 0;
  flip();
  function flip() {
    try {
      x = !x;
    } catch (e) {}
  }
  return x;
}

function objs(k: number): number {
  early();
  let x: Ev = { id: k, cbs: [] };
  x.cbs.push(() => x.id);
  later();
  function early() {
    try {
      x = spare;
    } catch (e) {}
  }
  function later() {
    x = make(x.id + 10, x.cbs);
  }
  Bun.gc(true);
  return x.cbs[0]();
}

function anys(k: number): string {
  early();
  let x: any = "s" + k;
  if (k % 2 === 0) x = { id: k };
  later();
  function early() {
    try {
      x = { id: -1 };
    } catch (e) {}
  }
  function later() {
    if (typeof x === "string") x = x + "!";
    else x = { id: x.id + 1, prev: x };
  }
  return typeof x === "string" ? x : String(x.id);
}

function views(text: string, k: number): string {
  early();
  let x = text.slice(k % 3, (k % 3) + 2);
  grow();
  function early() {
    try {
      x = text.slice(0, 1);
    } catch (e) {}
  }
  function grow() {
    x = x + "+";
  }
  return x;
}

function leaves(k: number): number {
  if (k % 2 === 0) return -1;
  if (k % 3 === 0) throw new Error("before " + k);
  let x: Ev = { id: k, cbs: [] };
  read();
  function read() {
    x = make(x.id + 1, []);
  }
  return x.id;
}

function round(n: number): string {
  let a = 0;
  let b = 0;
  let c = 0;
  let d = "";
  let e = "";
  let f = 0;
  for (let k = 0; k < n; k++) {
    a += ints(k);
    b += flags(k) ? 1 : 0;
    if (k < 50 || k % 1000 === 0) c += objs(k);
    const s = anys(k);
    const v = views("abcdef", k);
    if (k < 3) {
      d += s + ",";
      e += v + ",";
    }
    try {
      f += leaves(k);
    } catch (err) {
      f += 1000;
    }
  }
  Bun.gc(true);
  return a + " " + b + " " + c + " " + d + " " + e + " " + f;
}

console.log(round(3));
console.log(round(100000));
