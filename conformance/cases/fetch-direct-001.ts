// fetch called directly with inputs of every kind: a URL object, a
// number, an any holding a symbol or a string, a template string. Each
// converts as WebIDL's USVString does, and a conversion that throws
// rejects the promise instead of throwing at the call (fetch is a
// promise-returning operation). Nothing listens on the address, so each
// request that is sent rejects with the network error, a TypeError; the
// case needs no network. A local function that binds its own fetch is
// called as written.

const base = "http://127.0.0.1:1";

async function settle(label: string, p: Promise<Response>): Promise<void> {
  await p.then(
    (r) => console.log(label, "fulfilled", r.status),
    (e) => console.log(label, e.name, e instanceof TypeError),
  );
}

function local(fetch: (u: string) => number): number {
  return fetch("abc");
}

async function main(): Promise<void> {
  await settle("url", fetch(new URL("/x", base)));
  await settle("string", fetch(base + "/y"));
  await settle("template", fetch(`${base}/z`));
  const s: any = Symbol("s");
  let p: Promise<Response> | undefined;
  try {
    p = fetch(s);
    console.log("symbol returned a promise", p instanceof Promise);
  } catch (e) {
    console.log("symbol threw", e);
  }
  if (p !== undefined) {
    await settle("symbol", p);
  }
  await settle("number", fetch(5 as any));
  const a: any = base + "/w";
  await settle("any string", fetch(a));
  console.log("local", local((u) => u.length));
}

main();
