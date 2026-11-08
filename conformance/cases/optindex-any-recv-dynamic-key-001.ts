// an optional index on an any receiver by a key whose kind only its runtime value names
const y: any = [7, 8];
const k: any = 1;
console.log(y?.[k]);
const s = Symbol("q");
const o: any = { [s]: 3 };
console.log(o?.[s]);
const n: any = undefined;
console.log(n?.[k]);
console.log(y?.[undefined]);
