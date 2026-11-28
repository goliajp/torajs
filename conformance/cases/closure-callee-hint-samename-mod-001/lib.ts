function pick(): (n: number, f: (x: number) => number) => number { return (n, f) => f(n); }
export function user() {
  const op = pick();
  return op(1, (x) => x + 1);
}
