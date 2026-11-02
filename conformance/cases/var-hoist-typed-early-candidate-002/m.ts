// a module only import() reaches: its number and boolean typed vars
// written and updated through functions before their declarations run
// hold what was written, an update of the undefined binding is NaN, and
// the declarations overwrite them
function setN(): void { n = 5; }
export function pn(): string { return typeof n + ":" + n; }
function setB(): void { b = true; }
export function pb(): string { return typeof b + ":" + b; }
export function bump(): void { c++; }
console.log("m head", pn(), pb());
setN();
setB();
console.log("m set", pn(), pb(), n + 1, !b);
n++;
console.log("m incr", n, typeof n);
bump();
console.log("m bump", c, typeof c);
export var n: number = 1;
export var b: boolean = false;
export var c: number = 3;
bump();
console.log("m tail", pn(), pb(), c);
