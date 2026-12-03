export function outer(n?: number): number {
  function inner(a = b, b = 1) {
    return a + b;
  }
  return n === undefined ? inner() : inner(n);
}
