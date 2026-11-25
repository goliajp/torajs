// Array.from over an any array with a counting accessor, the mapping growing the source
const xs: any[] = [1, 2, 3];
let gets = 0;
Object.defineProperty(xs, 1, { get: () => { gets = gets + 1; return 20; }, configurable: true, enumerable: true });
const out = Array.from(xs, (v: any, i: number) => { if (i === 1) xs.push(4); return v; });
console.log(out.join(","), xs.length, gets);
