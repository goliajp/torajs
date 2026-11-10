// child_process output decoded as UTF-8, through a Buffer's toString()
// and through the encoding option alike: each ill-formed sequence
// becomes one U+FFFD and a leading byte order mark stays text
import { execFileSync, spawnSync } from "node:child_process";

const bytes = "\\357\\273\\277A\\377\\303(\\342\\202\\360\\237\\230\\200\\355\\240\\200Z\\300\\257";

function points(s: string): string {
  const out: string[] = [];
  for (let i = 0; i < s.length; i++) out.push(s.charCodeAt(i).toString(16));
  return out.join(" ");
}

const buf = execFileSync("printf", [bytes]);
console.log(buf.length, points(buf.toString()));
console.log(points(buf.toString("utf8")) === points(buf.toString()));
const enc = spawnSync("printf", [bytes], { encoding: "utf8" });
console.log(points(enc.stdout as string));
console.log(points(execFileSync("printf", [bytes], { encoding: "utf-8" })));
console.log(JSON.stringify(execFileSync("printf", ["\\357\\273\\277"]).toString()));
