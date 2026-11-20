// A Date method answering a Number answers NaN on an invalid date
// (§21.4.4); a Number's valueOf answers the number itself (§21.1.3.7).
// Every slot either reaches keeps the value as it is.
const bad = new Date(NaN);
const ok = new Date(86400000);
function isNaNn(n: number): boolean {
  return n !== n;
}

let last = 0;
function writeTime(d: Date): void {
  last = d.getTime();
}
writeTime(bad);
console.log("module let NaN", last !== last);
writeTime(ok);
console.log("module let", last);

let year = 0;
function writeYear(d: Date): void {
  year = d.getUTCFullYear();
}
writeYear(bad);
console.log("module let year NaN", year !== year);

console.log(
  "number param NaN",
  isNaNn(bad.getTime()),
  isNaNn(bad.valueOf()),
  isNaNn(bad.getFullYear()),
  isNaNn(bad.getMonth()),
  isNaNn(bad.getDate()),
  isNaNn(bad.getDay()),
  isNaNn(bad.getHours()),
  isNaNn(bad.getMinutes()),
  isNaNn(bad.getSeconds()),
  isNaNn(bad.getMilliseconds()),
  isNaNn(bad.getUTCFullYear()),
  isNaNn(bad.getUTCMonth()),
  isNaNn(bad.getUTCDate()),
  isNaNn(bad.getUTCHours()),
  isNaNn(bad.getTimezoneOffset()),
);
console.log("number param", isNaNn(ok.getTime()), ok.getUTCDate());

function month(d: Date): number {
  return d.getUTCMonth();
}
const m = month(bad);
console.log("function return NaN", m !== m, month(ok));

function setTimeNaN(d: Date): number {
  return d.setTime(NaN);
}
const st = setTimeNaN(new Date(0));
console.log("setTime return NaN", st !== st);

function setHoursOn(d: Date): number {
  return d.setHours(1);
}
const sh = setHoursOn(new Date(NaN));
console.log("setHours return NaN", sh !== sh);

const o = { t: 0 };
o.t = bad.getTime();
console.log("object field NaN", o.t !== o.t);
o.t = ok.getUTCHours();
console.log("object field", o.t);

const xs: number[] = [0];
xs[0] = bad.getUTCDay();
console.log("index write NaN", xs[0] !== xs[0]);
xs.push(bad.getUTCMinutes());
console.log("push NaN", xs[1] !== xs[1]);
xs.push(ok.getUTCFullYear());
console.log("push", xs[2]);

console.log("string index NaN", isNaNn(bad["getTime"]()));
o.t = bad["getTime"]();
console.log("string index field NaN", o.t !== o.t);
console.log("optional call NaN", isNaNn(bad?.getTime()));
o.t = bad?.getUTCDate();
console.log("optional call field NaN", o.t !== o.t);

let v = 0;
function writeValueOf(): void {
  v = Number("1.5").valueOf();
}
writeValueOf();
console.log("valueOf module let", v);
function twice(n: number): number {
  return n * 2;
}
console.log("valueOf number param", twice(Number("1.5").valueOf()));
function pi(): number {
  return Math.PI.valueOf();
}
console.log("valueOf function return", pi() === Math.PI);
o.t = Number("2.25").valueOf();
console.log("valueOf object field", o.t);
const ys: number[] = [];
ys.push(Number("0.5").valueOf());
console.log("valueOf push", ys[0]);
