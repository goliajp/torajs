class Box<T> {
  v: T;
  constructor(v: T) { this.v = v; }
  fmt(): string { return `<${this.v}>`; }
}
function show(b: Box<number>): string { return b.fmt(); }
function outer(b: Box<number>): string {
  try { return "ok " + show(b); } catch (e) { return "caught " + (e as Error).message; }
}
const boom = { toString(): string { throw new Error("boom"); } };
const a = new Box<any>(boom);
const w: Box<number> = a;
console.log(outer(new Box<number>(1.5)));
console.log(outer(w));
console.log(outer(new Box<any>(2.5)));
console.log("after");
