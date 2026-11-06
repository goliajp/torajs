// an `undefined`-typed initializer or field value runs for its effects
// before its slot takes the slot's undefined cell
let hits = 0;
function side(): undefined {
  hits++;
  return undefined;
}
function g(): void {
  hits += 10;
}
const a: Map<string, number> | undefined = side();
console.log("call", hits, a === undefined, a === null, typeof a);
const b: Map<string, number> | undefined = void g();
console.log("void", hits, b === undefined, b === null, typeof b);
const s: string | undefined = side();
console.log("str", hits, s === undefined, s === null, typeof s);
function inner() {
  const c: Date | undefined = side();
  const d: Date | undefined = void g();
  console.log("inner", hits, c === undefined, d === undefined, typeof c, typeof d);
}
inner();
const o: { m: Map<string, number> | undefined } = { m: new Map<string, number>() };
o.m = void g();
console.log("field", hits, o.m === undefined);
let x: Map<string, number> | undefined = new Map<string, number>();
x = side();
console.log("assign", hits, x === undefined);
