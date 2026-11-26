// Array.from over a parameter alias whose mapping function grows the source
const arr: string[] = [];
for (let i = 0; i < 3; i++) { arr[i] = "v" + i; }
function grow(): void { arr.push("g" + arr.length); }
function step(v: string, i: number): string { if (i === 0 || i === 3) grow(); return v + "|" + v.length; }
function run(xs: string[]): string[] { return Array.from(xs, step); }
const out = run(arr);
console.log(out.join(","), arr.length);
