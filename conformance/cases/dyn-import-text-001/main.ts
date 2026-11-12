// import() with literal options asking for a text module answers a
// namespace whose default is the file text, whatever the extension
// (import-text proposal); asked twice it is the same module
async function main(): Promise<void> {
  const t: any = await import("./data.txt", { with: { type: "text" } });
  console.log(JSON.stringify(t.default), Object.keys(t).join(","));
  const j: any = await import("./d.json", { with: { type: "text" } });
  console.log(typeof j.default, JSON.stringify(j.default));
  const again: any = await import("./data.txt", { with: { type: "text" } });
  console.log(again === t);
  const parsed: any = await import("./d.json", { with: { type: "json" } });
  console.log(parsed.default.a, parsed !== j);
}
main().catch((e: any) => console.log("rejected", e?.name, e?.message));
