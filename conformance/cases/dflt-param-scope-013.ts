// a closure written as a parameter default of an arrow or function
// expression reads the scope the function was defined in; a call through
// the value has no call site that could pad it, so the default runs in
// the function itself (ECMA-262 §10.2.11)
function writes() {
  let n = 1;
  const set = (k = () => { n = 4; }) => k();
  set();
  return n;
}
console.log("arrow default writes outer:", writes());

function reads() {
  let n = 1;
  const get = (k = () => n) => { n = 2; return k(); };
  return get();
}
console.log("arrow default reads outer:", reads());

function fnExpr() {
  let n = 1;
  const set = function (k = () => { n = 5; }) { k(); };
  set();
  return n;
}
console.log("function expression default:", fnExpr());

function priorAndOuter() {
  const base = 5;
  const s = (a: number, k = () => a + base) => k();
  return [s(2), s(3, () => 100)];
}
console.log("prior param and outer:", priorAndOuter());

function typed() {
  let n = 1;
  const s = (k: () => void = () => { n += 10; }) => { k(); k(); };
  s();
  s(() => { n = 0; });
  s(undefined);
  return n;
}
console.log("typed closure default:", typed());

function chained() {
  let n = 1;
  const s = (k = () => n, j = k) => j();
  n = 9;
  return s();
}
console.log("later default reads earlier:", chained());

function counted() {
  let calls = 0;
  const s = (k = () => { calls++; }) => k();
  s(undefined);
  s();
  s(() => {});
  return calls;
}
console.log("explicit undefined runs it:", counted());

class C {
  v = 3;
  m() {
    const s = (k = () => this.v) => k();
    return s();
  }
}
console.log("lexical this:", new C().m());

let top = 1;
function inFn() {
  const s = (k = () => { top = 8; }) => k();
  s();
}
inFn();
console.log("top-level binding:", top);

let lvl = 1;
const atTop = (k = () => lvl) => k();
lvl = 6;
console.log("top-level arrow reads top-level let:", atTop());
