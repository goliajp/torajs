// a primitive binding holding an `any` value as it is, as an element of
// a top-level array literal receiver: sort, some, every, find, findIndex
// and forEach hand their callback the value itself
const anyv: any = "5";
const s: any = "10";
const n: number = anyv;
const t: number = s;
console.log([t, n].sort((a, b) => a - b).join(), [n, t].sort().join());
console.log([t, n, 7].sort((a, b) => b - a).join());
console.log([n, n].some((x) => x === anyv), [n, t].some((x) => typeof x === "number"));
console.log([n, t].every((x) => typeof x === "string"), [n, t].every((x) => x > 6));
console.log([n, t].find((x) => x > 6), typeof [n, t].find((x) => (x as any) + 1 === "51"));
console.log([n, t].findIndex((x) => (x as any) + 1 === "101"));
const seen: string[] = [];
[n, t].forEach((x, i) => {
  seen.push(`${i}:${typeof x}:${x + 1}`);
});
console.log(seen.join());
let total = 0;
[n, t].forEach((x) => {
  total = total + x * 1;
});
console.log(total);
