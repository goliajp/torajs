// Strict tail calls in every tail position of a `return` expression
// (sec-static-semantics-hascallintailposition): the right operand of
// `&&`, `||`, `??` and of a comma, either arm of `?:`, nested inside
// one another, through a callee that is a declared function taking
// `any`, an `any` binding, a call's result, or a second function of a
// mutual recursion. One million rounds overflow the stack unless each
// round's frame is gone before the next one runs.
const DEPTH = 1000000;

function andDecl(n: any): any {
  if (n === 0) return "and-decl";
  return n > 0 && andDecl(n - 1);
}
function orDecl(n: any): any {
  if (n === 0) return "or-decl";
  return n % 2 === 7 || orDecl(n - 1);
}
function nullishDecl(n: any): any {
  if (n === 0) return "nullish-decl";
  return (n % 3 === 9 ? n : null) ?? nullishDecl(n - 1);
}
function commaDecl(n: any): any {
  if (n === 0) return "comma-decl";
  return (n + 1, commaDecl(n - 1));
}
function condAndDecl(n: any): any {
  return n === 0 ? "cond-and-decl" : n > 0 && condAndDecl(n - 1);
}
console.log(andDecl(DEPTH), orDecl(DEPTH), nullishDecl(DEPTH));
console.log(commaDecl(DEPTH), condAndDecl(DEPTH));

let andAny: any = function (n: any): any {
  if (n === 0) return "and-any";
  return n > 0 && andAny(n - 1);
};
let orAny: any = function (n: any): any {
  if (n === 0) return "or-any";
  return n < 0 || orAny(n - 1);
};
let nullishAny: any = function (n: any): any {
  if (n === 0) return "nullish-any";
  return (n < 0 ? n : undefined) ?? nullishAny(n - 1);
};
let commaAny: any = function (n: any): any {
  if (n === 0) return "comma-any";
  return (n * 2, commaAny(n - 1));
};
let mixAny: any = function (n: any): any {
  if (n === 0) return "mix-any";
  return n < 0 ? "never" : (n === -1 || (null ?? (n > 0 && mixAny(n - 1))));
};
console.log(andAny(DEPTH), orAny(DEPTH), nullishAny(DEPTH));
console.log(commaAny(DEPTH), mixAny(DEPTH));

const andHeld = function (n: any): any {
  if (n === 0) return "and-held";
  return n > 0 && getAndHeld()(n - 1);
};
function getAndHeld(): any {
  return andHeld;
}
const orHeld = function (n: any): any {
  if (n === 0) return "or-held";
  return n < 0 || getOrHeld()(n - 1);
};
function getOrHeld(): any {
  return orHeld;
}
const nullishHeld = function (n: any): any {
  if (n === 0) return "nullish-held";
  return (n < 0 ? 1 : null) ?? getNullishHeld()(n - 1);
};
function getNullishHeld(): any {
  return nullishHeld;
}
const commaHeld = function (n: any): any {
  if (n === 0) return "comma-held";
  return (n - 1, getCommaHeld()(n - 1));
};
function getCommaHeld(): any {
  return commaHeld;
}
console.log(andHeld(DEPTH), orHeld(DEPTH), nullishHeld(DEPTH), commaHeld(DEPTH));

function ping(n: any): any {
  if (n === 0) return "ping";
  return n > 0 && pong(n - 1);
}
function pong(n: any): any {
  if (n === 0) return "pong";
  return (n, n < 0 || ping(n - 1));
}
console.log(ping(DEPTH), ping(DEPTH + 1));
