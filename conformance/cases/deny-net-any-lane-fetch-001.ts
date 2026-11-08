// fetch called through a value held in an any slot reaches the same
// kernel a direct call does, so a build without net-out refuses it the
// same way: the promise rejects with an Error named NotCapable whose
// message names the capability. Bun has no such flag, so the expected
// output is written by hand from that rule; the address is one nothing
// listens on, so a request that did leave would still not answer the
// same way.
//
// build-flags: --deny-net

const f: any = fetch;
f("http://127.0.0.1:1/").then(
  (r: any) => console.log("fulfilled", r.status),
  (e: any) => console.log(e.name, e.message),
);

function relay(g: any, url: string): any {
  return g(url);
}
relay(fetch, "http://127.0.0.1:1/").catch((e: any) =>
  console.log("relayed", e instanceof Error, e.name),
);
