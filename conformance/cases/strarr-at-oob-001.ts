// §23.1.3.1 step 6 — `at` out of range on a split result answers undefined
const p = "/a?b".split("?");
console.log(p.at(5) ?? "d");
console.log(p.at(5) === undefined, p.at(-9) === undefined);
try { console.log(p.at(5).length); } catch (e) { console.log((e as Error).name); }
console.log(p.at(-1));
