// a non-tail recursion 20000 frames deep fits the main thread's stack
// on every engine and returns normally
function depth(n: number): number {
  if (n === 0) return 0;
  return 1 + depth(n - 1);
}
console.log(depth(20000));
