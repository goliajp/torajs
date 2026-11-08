// fetch read as a value is a function like any other: typeof, its name
// and length, identity through an any slot and through the global
// object, and handing it to another function. Nothing is requested.

const f: any = fetch;
console.log(typeof fetch, typeof f);
console.log(fetch.name, fetch.length);
console.log(f === fetch, globalThis.fetch === fetch);

function kind(g: any): string {
  return typeof g;
}
console.log(kind(fetch));

const held: any[] = [fetch];
console.log(typeof held[0], held[0] === f);
