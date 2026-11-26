// Array.from whose mapping function grows the source
const xs: number[] = [1, 2, 3];
const out = Array.from(xs, (v: number, i: number) => { if (i === 1) xs.push(9); return v * 10; });
console.log(String(out), xs.length);
