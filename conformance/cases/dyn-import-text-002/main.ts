// A text module reached by import() is the module a static import of
// the same request names: the same namespace and the same default
// export, however often it is asked for (import-text proposal).
import s from "./f.txt" with { type: "text" };
import * as ns from "./f.txt" with { type: "text" };
async function main(): Promise<void> {
  const d: any = await import("./f.txt", { with: { type: "text" } });
  console.log(d.default === s, d === ns, Object.keys(d).join(","));
  const again: any = await import("./f.txt", { with: { type: "text" } });
  console.log(again === d, JSON.stringify(again.default));
}
main().catch((e: any) => console.log("rejected", e?.name, e?.message));
