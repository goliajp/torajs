function op(n: number, a: (s: string) => string) { return a("v" + n); }
export function run() { return op(2, (s) => s + "!"); }
