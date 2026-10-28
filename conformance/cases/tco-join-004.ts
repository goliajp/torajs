"use strict";
// Left operands of `&&` / `||` / `??` in front of a strict tail call
// that are functions or answer undefined: a choice between top-level
// functions and a named function come back as the function itself, and
// a call typed void is undefined, so `||` and `??` go on to the call.
// The chains are deep enough that a kept frame per round overflows
// the stack.
const DEPTH = 200000;

function sq(x: any) {
  return x * x;
}
function dbl(x: any) {
  return x + x;
}

// a choice of functions decides `||` at once and is the answer
function pick(k: any, n: any): any {
  return (k ? sq : dbl) || pick(k, n - 1);
}
console.log(pick(1, 5)(3), pick(0, 5)(3), pick(1, 5) === sq);

// and lets `&&` go on, down a deep chain, to a function at the bottom
function walk(k: any, n: any): any {
  if (n === 0) return k ? sq : dbl;
  return (k ? sq : dbl) && walk(k, n - 1);
}
console.log(walk(1, DEPTH)(4), walk(0, DEPTH)(4));

// a named function on the left of `||` and `??`
function named(n: any): any {
  return sq || named(n - 1);
}
function namedNullish(n: any): any {
  return dbl ?? namedNullish(n - 1);
}
console.log(named(1)(5), namedNullish(1)(5));

// a call typed void answers undefined: `||` and `??` run the call
let count = 0;
function tick(n: number): void {
  count += n > 0 ? 1 : 0;
}
function ors(n: any): any {
  if (n === 0) return count;
  return tick(n) || ors(n - 1);
}
function nullish(n: any): any {
  if (n === 0) return count;
  return tick(n) ?? nullish(n - 1);
}
console.log(ors(DEPTH), nullish(DEPTH), count);
