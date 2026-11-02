const vals: any[] = [undefined, null, 0, -0, NaN, 1.5, 7, "", "u", "undefined", false, true, {}, [], [undefined], Symbol("s"), 1n, () => 1];
const sparse: any[] = [1, , 3];
let out = "";
for (const v of vals) out += (v === undefined ? "U" : "-") + (v !== undefined ? "u" : "-") + (v === null ? "N" : "-") + (v !== null ? "n" : "-") + (undefined === v ? "L" : "-") + (null === v ? "M" : "-") + " ";
console.log(out);
console.log(sparse[1] === undefined, sparse[1] === null, sparse[5] === undefined);
const o: any = { a: undefined, b: null };
console.log(o.a === undefined, o.b === null, o.c === undefined, o.b === undefined, o.a === null);
function f(x?: any) { return x === undefined; }
console.log(f(), f(undefined), f(null), f(0));
const m = new Map<string, any>();
console.log(m.get("x") === undefined, [1, 2].find((x) => x > 5) === undefined);
