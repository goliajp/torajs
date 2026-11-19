// A program's own binding named `Proxy` shadows the global one, so
// reading it as a value reads that binding.
function Proxy(n: number): number {
  return n * 7;
}
const P = Proxy;
console.log(P(6), typeof Proxy);
