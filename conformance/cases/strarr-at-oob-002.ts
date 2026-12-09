// §23.1.3.1 step 6 — `at` out of range on a string[] answers undefined
const xs: string[] = ["a", "b"];
console.log(xs.at(5) ?? "d");
console.log(xs.at(5) === undefined, xs.at(-9) === undefined);
try { console.log(xs.at(5).length); } catch (e) { console.log((e as Error).name); }
console.log(xs.at(-1));
