function* g(): Generator<number> { yield 1; yield 2; }
type __step_g = number;
const v: __step_g = 5;
console.log([...g()].join(","), v);
