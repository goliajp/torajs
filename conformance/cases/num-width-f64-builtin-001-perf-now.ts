// performance.now() answers a fractional millisecond count; every slot it
// reaches keeps the fraction. Each probe samples until it sees one.
function frac(n: number): boolean {
  return n !== Math.floor(n);
}

let last = -1;
function writeModuleLet(): void {
  last = performance.now();
}
let s1 = false;
for (let i = 0; i < 1000 && !s1; i++) {
  writeModuleLet();
  if (frac(last)) s1 = true;
}
console.log("module let", s1, last >= 0);

let top = -1;
top = performance.now();
console.log("toplevel let", top >= 0);

let annotated: number = -1;
function writeAnnotated(): void {
  annotated = performance.now();
}
writeAnnotated();
console.log("annotated let", annotated >= 0);

function localLet(): boolean {
  let x = -1;
  let s = false;
  for (let i = 0; i < 1000 && !s; i++) {
    x = performance.now();
    if (x !== Math.floor(x)) s = true;
  }
  return s;
}
console.log("local let", localLet());

function closureLet(): boolean {
  let x = -1;
  const set = (): void => {
    x = performance.now();
  };
  let s = false;
  for (let i = 0; i < 1000 && !s; i++) {
    set();
    if (x !== Math.floor(x)) s = true;
  }
  return s;
}
console.log("closure-assigned let", closureLet());

let s2 = false;
for (let i = 0; i < 1000 && !s2; i++) if (frac(performance.now())) s2 = true;
console.log("number param", s2);

function now2(): number {
  return performance.now();
}
let s3 = false;
for (let i = 0; i < 1000 && !s3; i++) {
  const v = now2();
  if (v !== Math.floor(v)) s3 = true;
}
console.log("function return", s3);

const o = { t: 0 };
let s4 = false;
for (let i = 0; i < 1000 && !s4; i++) {
  o.t = performance.now();
  if (o.t !== Math.floor(o.t)) s4 = true;
}
console.log("object field", s4);

class Clock {
  t = -1;
  tick(): void {
    this.t = performance.now();
  }
}
const c = new Clock();
let s5 = false;
for (let i = 0; i < 1000 && !s5; i++) {
  c.tick();
  if (c.t !== Math.floor(c.t)) s5 = true;
}
console.log("class field", s5);

const xs: number[] = [0];
let s6 = false;
for (let i = 0; i < 1000 && !s6; i++) {
  xs[0] = performance.now();
  if (xs[0] !== Math.floor(xs[0])) s6 = true;
}
console.log("index write", s6);

const ys: number[] = [];
let s7 = false;
for (let i = 0; i < 1000 && !s7; i++) {
  ys.push(performance.now());
  const v = ys[ys.length - 1];
  if (v !== Math.floor(v)) s7 = true;
}
console.log("push", s7);

const a = performance.now();
const b = performance.now();
console.log("difference", b - a >= 0, typeof a);
