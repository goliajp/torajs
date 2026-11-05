// an element held boxed reaches a callback's pointer parameter as
// itself: `undefined` stays undefined, `null` stays null
function r(...xs: (Map<string, number> | undefined)[]): string {
  return xs.map(x => x === undefined ? "u" : "m" + x.size).join("");
}
const fr: (...xs: (Map<string, number> | undefined)[]) => string = r;
console.log(fr(undefined, new Map()), r(undefined, new Map()));

function a(x?: Map<string, number> | null): string {
  return x === null ? "null" : x === undefined ? "undef" : "m" + x.size;
}
const us: (Map<string, number> | undefined)[] = [undefined, new Map([["k", 1]])];
console.log(us.map(x => a(x)).join(","));
us.forEach(x => console.log(typeof x, x === undefined));
console.log(us.filter(x => x === undefined).length, us.some(x => x === undefined), us.findIndex(x => x === undefined));

const ns: (number[] | null | undefined)[] = [null, undefined, [1, 2]];
console.log(ns.map(x => x === null ? "n" : x === undefined ? "u" : "a" + x.length).join(""));

const fs: ((() => number) | undefined)[] = [undefined, () => 3];
console.log(fs.map(f => f === undefined ? -1 : f()).join(","));
