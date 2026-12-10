// §23.1.3.1 step 6 — every reader of an out-of-range string[] `at` sees undefined
const xs: string[] = ["a", "b"];
console.log(typeof xs.at(5), typeof xs.at(-3));
console.log("x" + xs.at(5), `${xs.at(-3)}`);
const v = xs.at(5);
console.log(v ?? "d", v === undefined, v?.length);
console.log(JSON.stringify([xs.at(5)]), xs.at(5) ? "t" : "f");
function pick(a: string[], k: number): string | undefined { return a.at(k); }
console.log(pick(xs, 9) ?? "miss", pick(xs, 0));
