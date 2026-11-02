// §16.1.7 / §10.2.11 — a typed `var` written before its declaration runs
// holds what was written: the write lands in the binding, a later read
// sees it, and the declaration's own initializer overwrites it
function setN(): void { n = 5; }
function getN(): string { return typeof n + ":" + n; }
console.log(getN());
setN();
console.log(getN(), n);
var n: number = 1;
console.log(getN(), n);

// an update on the undefined binding is NaN
function bump(): void { c++; }
bump();
console.log(c, typeof c);
var c: number = 3;
bump();
console.log(c);

// written directly in the list, then read
y = 7;
console.log(y, typeof y);
var y: number = 2;
console.log(y);

// a closure writes a string
const setS = () => { s = "w"; };
console.log(typeof s);
setS();
console.log(s, typeof s, s.length);
var s: string = "d";
console.log(s);

// a boolean, through a function and directly
function setB(): void { b = true; }
function readB(): string { return typeof b + ":" + b; }
console.log(readB());
setB();
console.log(readB(), b);
var b: boolean = false;
console.log(readB(), b);
d = true;
console.log(d, typeof d);
var d: boolean = false;
console.log(d);

// pointer-shaped: an array through a function, an object directly
function setA(): void { a = [9, 8]; }
function readA(): string { return typeof a + ":" + String(a); }
console.log(readA());
setA();
console.log(readA(), a.length);
var a = [1];
console.log(readA(), a.length);
function readO(): string { return typeof o + ":" + (o === undefined); }
console.log(readO());
o = { k: 3 };
console.log(readO(), o.k);
var o = { k: 1 };
console.log(o.k);
