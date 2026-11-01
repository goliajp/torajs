// import() of a .json file whose text is not a JSON document fails its
// load (ParseJSONModule), so the promise rejects with a SyntaxError; a
// source module resolves when asked for plainly and rejects with a
// SyntaxError when the same module is asked for as JSON
function show(tag: string, p: Promise<any>): Promise<void> {
  return p.then((m: any) => { console.log(tag, "ok", m.x); },
                (e: any) => { console.log(tag, "reject", e.name); });
}
async function main(): Promise<void> {
  await show("bad", import("./bad.json"));
  await show("badattr", import("./bad.json", { with: { type: "json" } }));
  await show("plain", import("./lib.ts"));
  await show("asjson", import("./lib.ts", { with: { type: "json" } }));
  await show("again", import("./lib.ts"));
}
main();
