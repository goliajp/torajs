function* g(): Generator<number> { yield 1; yield 2; }
function __genany_g(): string { return "user"; }
console.log(__genany_g(), [...g()].join(","));
