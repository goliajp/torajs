// A call through fetch held as a value that passes an init object
// sends the request it asks for (a POST here) rather than a plain GET,
// and an init of undefined is no options at all. The address is one
// nothing listens on, so both reject with the network error; the
// expected output is bun's, whose message the runtime follows.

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
