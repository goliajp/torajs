// Other spellings of a call answering a double, and reads with no container
// key of their own: each keeps the fraction in every slot it reaches.
function frac(n: number): boolean {
  return n !== Math.floor(n);
}

let last = -1;
function writeIndexed(): void {
  last = performance["now"]();
}
let s1 = false;
for (let i = 0; i < 1000 && !s1; i++) {
  writeIndexed();
  if (frac(last)) s1 = true;
}
console.log("string index module let", s1);
let s2 = false;
for (let i = 0; i < 1000 && !s2; i++) if (frac(performance["now"]())) s2 = true;
console.log("string index number param", s2);
function indexed(): number {
  return performance["now"]();
}
let s3 = false;
for (let i = 0; i < 1000 && !s3; i++) if (frac(indexed())) s3 = true;
console.log("string index function return", s3);
const o = { t: 0 };
let s4 = false;
for (let i = 0; i < 1000 && !s4; i++) {
  o.t = performance["now"]();
  if (frac(o.t)) s4 = true;
}
console.log("string index object field", s4);
const xs: number[] = [];
let s5 = false;
for (let i = 0; i < 1000 && !s5; i++) {
  xs.push(performance["now"]());
  if (frac(xs[xs.length - 1])) s5 = true;
}
console.log("string index push", s5);

let s6 = false;
for (let i = 0; i < 1000 && !s6; i++) if (frac(globalThis.performance.now())) s6 = true;
console.log("globalThis number param", s6);

let viaCall = -1;
function writeViaCall(): void {
  viaCall = performance.now.call(performance);
}
let s7 = false;
for (let i = 0; i < 1000 && !s7; i++) {
  writeViaCall();
  if (frac(viaCall)) s7 = true;
}
console.log("call module let", s7);
let s8 = false;
for (let i = 0; i < 1000 && !s8; i++) if (frac(performance.now.call(performance))) s8 = true;
console.log("call number param", s8);

const { now } = performance;
let s9 = false;
for (let i = 0; i < 1000 && !s9; i++) if (frac(now())) s9 = true;
console.log("destructured number param", s9);

let optional = -1;
function writeOptional(): void {
  optional = performance?.now();
}
let s10 = false;
for (let i = 0; i < 1000 && !s10; i++) {
  writeOptional();
  if (frac(optional)) s10 = true;
}
console.log("optional call module let", s10);
let s11 = false;
for (let i = 0; i < 1000 && !s11; i++) if (frac(performance?.now())) s11 = true;
console.log("optional call number param", s11);

console.log("optional Math call number param", frac(Math.sqrt?.(2)));
const sqrt = Math.sqrt;
console.log("Math alias number param", frac(sqrt(2)));
o.t = sqrt(2);
console.log("Math alias object field", frac(o.t));

const q: { x: number } | undefined = { x: 1.5 };
let qv = 0;
function writeOptChain(): void {
  qv = q?.x;
}
writeOptChain();
console.log("optional read module let", qv);
function readOptChain(): number {
  return q?.x;
}
console.log("optional read function return", readOptChain());
const ys: number[] | undefined = [2.5];
console.log("optional index number param", frac(ys?.[0]));

const r = { x: 1.5 };
let incr = 0;
function writeIncr(): void {
  incr = r.x++;
}
writeIncr();
console.log("member increment module let", incr, r.x);
function id(n: number): number {
  return n;
}
console.log("member increment number param", id(r.x++), r.x);
function incrReturn(): number {
  return r.x++;
}
console.log("member increment function return", incrReturn());
o.t = r.x++;
console.log("member increment object field", o.t);
