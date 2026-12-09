// a spread source that started as an array literal and was later given
// a Set iterates the Set: into a push, into a fixed-arity call
function f(a: number, b: number): number {
  return a + b;
}

let s1: any = [1, 2];
s1 = new Set([7, 8]);
const xs: number[] = [9];
xs.push(...s1);
console.log("push any", xs.length, xs.join(","));

let s2 = [1, 2];
s2 = new Set([7, 8]) as any;
const ys: number[] = [9];
ys.push(...s2);
console.log("push let", ys.length, ys.join(","));

let s3: any = [1, 2];
console.log("call before", f(...s3));
s3 = new Set([7, 8]);
console.log("call after", f(...s3));

let s4 = [1, 2];
function reset(): void {
  s4 = new Set([30, 40]) as any;
}
reset();
console.log("call fn write", f(...s4));

let s5: any = [1, 2];
for (s5 of [new Set([5, 6])]) {
}
const zs: number[] = [];
zs.push(...s5);
console.log("for-of write", zs.length, zs.join(","));
