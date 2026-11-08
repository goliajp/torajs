// Request options are not implemented yet. A call through fetch held
// as a value that passes an init object must not send the plain GET it
// would otherwise send: its promise rejects with a TypeError that says
// options are not supported. bun sends the POST, so the first line is
// written by hand from that rule; the rest is bun's output. An init of
// undefined is no options at all and requests as usual. The address is
// one nothing listens on, so the case needs no network.

const url = "http://127.0.0.1:1/";
const f: any = fetch;

async function main(): Promise<void> {
  await f(url, { method: "POST", body: "x" }).then(
    (r: any) => console.log("fulfilled", r.status),
    (e: any) => console.log(e.name, e instanceof TypeError, e.message),
  );
  await f(url, undefined).then(
    (r: any) => console.log("fulfilled", r.status),
    (e: any) => console.log("plain request", e.name),
  );
  console.log(fetch.length, f.length);
}

main();
