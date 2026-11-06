// `Object.assign(globalThis, { fetch: mock })` writes the global
// object's fetch property like an assignment does, so a bare call that
// follows reaches the double, never the network. Nothing is requested.

const mock: any = (u: string) => Promise.resolve("mock " + u);
Object.assign(globalThis, { tag: 1, fetch: mock });
fetch("a").then((r: any) => console.log(r));
fetch("b").then((r: any) => console.log(r));
