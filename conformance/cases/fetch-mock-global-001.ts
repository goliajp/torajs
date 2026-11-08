// fetch is a property of the global object, so a test double written
// there replaces it for every bare call that follows: through
// globalThis or through the bare name, the two always agree, and
// writing the original back restores it. Nothing is requested except
// the last call, to an address nothing listens on.

const m1: any = (u: string) => Promise.resolve("m1 " + u);
const m2: any = (u: string) => Promise.resolve("m2 " + u);
const real: any = fetch;

async function main(): Promise<void> {
  globalThis.fetch = m1;
  console.log(fetch === m1, typeof fetch);
  console.log(await fetch("a"));
  install(m2);
  console.log(globalThis.fetch === m2, fetch === m2);
  console.log(await fetch("b"));
  globalThis.fetch = real;
  console.log(fetch === real, fetch.name);
  await fetch("http://127.0.0.1:1/").then(
    (r: any) => console.log("fulfilled", r.status),
    (e: any) => console.log("real", e.name),
  );
}

function install(m: any): void {
  fetch = m;
}

main();
