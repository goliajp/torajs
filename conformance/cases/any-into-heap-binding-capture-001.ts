// a heap-typed binding holding an any value, read from a closure and
// from a function body as a module-level binding
function pick(n: number): any {
  if (n > 99) return new Map<string, number>();
  return 5;
}
const a: any = pick(process.argv.length);
const m: Map<string, number> = a;
let r: RegExp = /x/;
r = a;
const read = (): string => typeof m + " " + m.size;
function show(): void {
  console.log("fn", typeof r);
  try {
    console.log("fn source", r.source);
  } catch (e: any) {
    console.log("fn throws", e instanceof TypeError);
  }
}
console.log("closure", read());
show();
const b: any = new Date(0);
const d: Date = b;
const late = (): number => d.getTime();
console.log("date", late());
