// a program with no AbortSignal: no value it can pass as a fetch
// init's signal is one, so any but null or undefined is the TypeError
// of the init's WebIDL conversion, and the promise rejects with it
const url = "http://127.0.0.1:1/";
async function main(): Promise<void> {
  for (const s of [1, "x", {}, { aborted: true, reason: 0 }] as any[]) {
    await fetch(url, { signal: s }).then(
      (r: any) => console.log("fulfilled", r.status),
      (e: any) => console.log(typeof s, e.name, e.message),
    );
  }
}
main();
