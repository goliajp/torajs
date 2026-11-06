// A bare `fetch = mock` at a site no scope binds writes the global
// object's property even where a function elsewhere declares a local
// of that name: the local stays its own, and every call of the bare
// name reaches the double. Nothing is requested.

function local(): number {
  const fetch = 5;
  return fetch;
}

function param(fetch: any): any {
  fetch = "p";
  return fetch;
}

fetch = ((u: string) => Promise.resolve("mock " + u)) as any;
const f: any = fetch;
f("a").then((r: any) => console.log(r));
fetch("b").then((r: any) => console.log(r));
console.log(local(), param(0), typeof globalThis.fetch);
