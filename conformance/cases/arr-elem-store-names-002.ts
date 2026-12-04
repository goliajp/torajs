// an untyped arrow inserted by `toSpliced` into an array of
// `(n: number) => number` takes that type and is called through it
const fs: ((n: number) => number)[] = [(n) => n * 2];
const g = fs.toSpliced(1, 0, (n) => n + 1);
console.log(g.length, g[0](3), g[1](3));
