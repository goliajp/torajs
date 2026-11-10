// A `let` declared in a switch clause is one binding for the whole case
// block, and the clauses run in source order wherever the `default` is
// written: a later clause reads and writes the binding an earlier one
// declared, even when a same-named binding lives in another block.

function defaultFirst(k: number): number {
  let s: number = 0;
  { let i: number = 3; s = s + i; }
  switch (k) {
    default:
      let i: number = 2;
    case 1:
      i = i + 0.5;
      s = s + i;
  }
  return s;
}
console.log(defaultFirst(0));

function defaultMiddle(k: number): number {
  let s: number = 0;
  { let i: number = 7; s = s + i; }
  switch (k) {
    case 1:
      s = s + 100;
      break;
    default:
      let i: number = 4;
    case 2:
      i = i * 1.5 + 0.25;
    case 3:
      s = s + i;
  }
  return s;
}
console.log(defaultMiddle(0));
console.log(defaultMiddle(1));

function defaultLast(k: number): number {
  let s: number = 0;
  { let j: number = 1; s = s + j; }
  switch (k) {
    case 1:
      let j: number = 10;
      j = j / 4;
      s = s + j;
    default:
      s = s + 1;
  }
  return s;
}
console.log(defaultLast(1));
console.log(defaultLast(2));

// two switches and a block each declare `i` and `j`; each binding keeps
// what its own clauses write
function twoSwitches(k: number): number {
  let s: number = 0;
  { let i: number = 5; let j: number = 6; s = s + i * j; }
  switch (k) {
    default:
      let i: number = 1;
      i = i + 0.75;
      s = s + i;
    case 9:
      let j: number = 8;
      s = s + j;
  }
  switch (k + 1) {
    case 9:
      s = s - 1;
    default:
      let j: number = 3;
    case 10:
      let i: number = 2;
      i = i * 3;
      s = s + i + j;
  }
  return s;
}
console.log(twoSwitches(0));

// fall-through carries one binding across three clauses
function fallThrough(k: number): number {
  let t: number = 0;
  { let v: number = 2; t = t + v; }
  switch (k) {
    default:
      let v: number = 1;
    case 5:
      v = v + 0.5;
    case 6:
      v = v * 3;
      t = t + v;
      break;
    case 7:
      t = t - 1;
  }
  { let v: number = 9; t = t + v; }
  return t;
}
console.log(fallThrough(0));
console.log(fallThrough(7));

// integral bindings in clauses stay exact through a loop
function counters(n: number): number {
  let s: number = 0;
  { let c: number = 0; while (c < n) { s = s + c; c = c + 1; } }
  switch (n) {
    default:
      let c: number = n;
    case 1:
      while (c > 0) { s = s + c; c = c - 2; }
  }
  return s;
}
console.log(counters(11));
