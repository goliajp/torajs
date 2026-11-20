// A bytes module reached by import() is the module a static import of
// the same request names (HostLoadImportedModule answers one Module
// Record per request): the same namespace and the same default export,
// however often it is asked for. A file reached only by import() is
// one module too. The same file asked for as text is another module.
// bun does not implement import-bytes; main.expected follows the
// proposal text.
import s from "./f.bin" with { type: "bytes" };
import * as ns from "./f.bin" with { type: "bytes" };
async function main(): Promise<void> {
  const d: any = await import("./f.bin", { with: { type: "bytes" } });
  console.log(d.default === s, d === ns, d.default.length, d.default.buffer.immutable);
  const again: any = await import("./f.bin", { with: { type: "bytes" } });
  console.log(again === d, again.default === s, Object.keys(d).join(","));
  console.log(Array.from(s).join(","));
  const g1: any = await import("./g.bin", { with: { type: "bytes" } });
  const g2: any = await import("./g.bin", { with: { type: "bytes" } });
  console.log(g1 === g2, g1.default === g2.default, g1.default.buffer.immutable);
  console.log(Array.from(g1.default).join(","));
  const t: any = await import("./f.bin", { with: { type: "text" } });
  console.log(typeof t.default, t !== d);
}
main().catch((e: any) => console.log("rejected", e?.name, e?.message));
