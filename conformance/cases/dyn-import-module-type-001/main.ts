// an unknown import attribute key rejects import() with a TypeError
// before anything loads (§13.3.10 EvaluateImportCall), and names that
// key even beside an unsupported type; `type` is a supported key, so a
// module type tr cannot load fails the load instead (§16.2.1.10
// HostLoadImportedModule), also a TypeError. bun resolves all of these,
// which is why `main.expected` pins the output.
function show(tag: string, p: Promise<any>): Promise<void> {
  return p.then((m: any) => { console.log(tag, "ok", m.default); },
                (e: any) => { console.log(tag, "reject", e.name, e.message); });
}
async function main(): Promise<void> {
  await show("json", import("./d.json", { with: { type: "json" } }));
  await show("css", import("./d.json", { with: { type: "css" } } as any));
  await show("key", import("./d.json", { with: { type: "json", mode: "x" } } as any));
  await show("both", import("./d.json", { with: { type: "css", mode: "x" } } as any));
}
main();
