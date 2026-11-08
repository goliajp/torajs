// a binding spelled like a global function (`gc`) reads its own value's
// `length` / `name`, not that function's
function give(x: any): any {
  return x;
}
const o: any = { s: "x" };
const gc: any = give(o);
console.log(gc.length, gc.name, gc.s);
const L = gc.length;
console.log(L === undefined);

function inner(): void {
  const gc: any = give([1, 2, 3]);
  console.log(gc.length);
  const gs: any = "abcd";
  const gc2: any = gs;
  console.log(gc2.length);
}
inner();

let gcs: any = give({ length: 7, name: "n" });
console.log(gcs.length, gcs.name);

function f(a: number, b: number): number {
  return a + b;
}
console.log(f.length, f.name);

function h3(a: number, b: number, c: number): number {
  return a + b + c;
}
function shadowsTop(): void {
  const h3: any = { length: 9 };
  console.log(h3.length);
}
shadowsTop();
function readsGlobal(): any {
  return gc.s;
}
console.log(readsGlobal(), h3.length);
