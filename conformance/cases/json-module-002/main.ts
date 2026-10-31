// `with { type: "json" }` on static imports, re-exports and import():
// every request with the attribute reaches the one JSON module, whose
// namespace holds the parsed document as `default`; import() of a
// .json file loads it with or without the attribute, and asking for a
// source module as JSON rejects with a SyntaxError
import config from "./config.json" with { type: "json" };
import * as ns from "./config.json" with { "type": "json" };
import { default as again } from "./config.json" with { type: "json" };
import { list, listNs } from "./other";

console.log(config.name, config.port, config.tags.join("|"));
console.log(ns.default === config, again === config);
console.log(list.length, list[2], listNs.default === list);

async function main(): Promise<void> {
  const viaAttr: any = await import("./config.json", { with: { type: "json" } });
  console.log(viaAttr.default === config, viaAttr.default.name);
  const bare: any = await import("./extra.json");
  console.log(JSON.stringify(bare.default));
  await import("./plain.ts", { with: { type: "json" } }).then(
    () => console.log("plain resolved"),
    (e: any) => console.log("plain rejected", e.name),
  );
  await import("./extra.json", { with: { type: 1 } } as any).then(
    () => console.log("number resolved"),
    (e: any) => console.log("number rejected", e.name),
  );
}

main();
