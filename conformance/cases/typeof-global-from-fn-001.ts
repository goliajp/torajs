// a function's typeof on a top-level binding that may hold undefined
// answers for the value it holds
const g: Set<number> | undefined = process.argv.length > 100 ? new Set<number>() : undefined;
const xs: number[][] = [];
const e = xs[3];
function f(): void {
  console.log(typeof g, typeof e);
}
f();
