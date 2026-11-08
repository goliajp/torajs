// A top-level function the program names fetch stays what its bare
// calls and reads reach after a test double is written on the global
// object; nothing is requested.

function fetch(u: string): string {
  return "own " + u;
}

globalThis.fetch = ((u: string) => Promise.resolve("mock " + u)) as any;
console.log(fetch("a"));
const f = fetch;
console.log(f("b"), typeof fetch);
(globalThis.fetch as any)("c").then((s: string) => console.log(s));
