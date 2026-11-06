// A program built with --deny-net has no net-out capability: the link
// put a refusal in place of the kernel fetch sends through, so fetch
// sends nothing and its promise rejects with an Error named NotCapable
// whose message names the capability (the deny model of Deno, whose
// NotCapable is likewise an Error subclass). Bun has no such flag, so
// the expected output is written by hand from that rule; the address
// is one nothing listens on, so a request that did leave would still
// not answer the same way.
//
// build-flags: --deny-net

async function viaAwait(): Promise<void> {
  try {
    const r = await fetch("http://127.0.0.1:1/");
    console.log("fulfilled", r.status);
  } catch (e) {
    console.log(e instanceof Error, e instanceof TypeError);
    console.log(e.name);
    console.log(e.message);
    console.log(String(e));
    console.log(e.stack.split("\n")[0]);
  }
}

// the promise is already settled when fetch returns; awaiting it later
// still rejects
async function heldPromise(): Promise<void> {
  const p = fetch("http://127.0.0.1:1/");
  console.log("returned");
  try {
    await p;
    console.log("fulfilled");
  } catch (e) {
    console.log("rejected", e.name);
  }
}

async function main(): Promise<void> {
  await viaAwait();
  await heldPromise();
}

main();
