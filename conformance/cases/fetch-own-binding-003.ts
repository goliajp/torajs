// A top-level binding the program names fetch is the one its reads
// reach, even where the program also writes the global object's
// property of that name; nothing is requested.

let fetch: any = (u: string) => "own " + u;
console.log(fetch("a"));
fetch = (u: string) => "own2 " + u;
console.log(fetch("b"));
(globalThis as any).fetch = (u: string) => "global " + u;
console.log(fetch("c"), (globalThis as any).fetch("d"));
const f: any = fetch;
console.log(f("e"));
function r(): any {
  return fetch;
}
console.log(r()("f"));
