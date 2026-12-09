function* g(): Generator<number> { yield 1; yield 2; }
function __step_g(): string { return "user"; }
// @ts-ignore
console.log(__step_g(), [...g()].join(","), typeof __genany_g);
