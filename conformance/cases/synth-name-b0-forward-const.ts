function f(n: number): number { return n + 1; }
const __forward_f = "user";
const xs = [1, 2].map(f);
console.log(__forward_f, xs.join(","));
