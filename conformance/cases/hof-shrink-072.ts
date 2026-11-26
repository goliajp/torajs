// Array.from over an any-element array whose mapping function grows it
const xs: any[] = [1, "a", { k: 2 }];
const out = Array.from(xs, (v: any, i: number) => { if (i === 0) xs.push("z" + xs.length); return typeof v; });
console.log(out.join(","), xs.length);
