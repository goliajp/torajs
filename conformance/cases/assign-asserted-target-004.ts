// Array destructuring targets under a type assertion: the element lands
// in the reference under it, and a property target still evaluates its
// reference before the iterator steps to its element.

let k = 1;
[k as any] = [5];
console.log(k);

let x = 1, y = 2;
[x as any, y!] = [y, x];
console.log(x, y);

let w = 5;
[w as any] = ["str"];
console.log(w, typeof w);

const log: string[] = [];
const o: any = {};
function key(k: string): string {
  log.push("key " + k);
  return k;
}
function* src() {
  log.push("step 1");
  yield 1;
  log.push("step 2");
  yield 2;
  log.push("step 3");
  yield 3;
}
let r: number[] = [];
[o[key("a")] as any, o[key("b")]!, ...(r as any)] = src();
console.log(log.join("; "));
console.log(o.a, o.b, JSON.stringify(r));
