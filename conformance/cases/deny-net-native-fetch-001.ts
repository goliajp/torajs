// A program whose fetch answers the native response cell (each response
// read only through its attributes) and is built with --deny-net gets
// the same refusal as one with the injected Response class: the link
// put a refusal in place of the cell's kernel too, so fetch sends
// nothing and its promise rejects with an Error named NotCapable. Bun
// has no such flag, so the expected output is written by hand from that
// rule; the address is one nothing listens on.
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
  }
}

async function viaThen(): Promise<void> {
  await fetch("http://127.0.0.1:1/").then(
    (r) => console.log("fulfilled", r.ok),
    (e) => console.log("rejected", e.name),
  );
}

async function main(): Promise<void> {
  await viaAwait();
  await viaThen();
}

main();
