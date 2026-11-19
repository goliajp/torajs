// Immediately called closures whose returns are typed keep them.
const s: string = "x";
console.log(typeof ((): string => s)(), ((): number => 1 + 2)());
const n = ((k: number): number => k * 2)(21);
console.log(n + 1, typeof n);
