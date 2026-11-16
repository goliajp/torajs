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

const win = process.platform === "win32";

// the same bytes as the printf format, written by powershell on Windows
function psWrite(format: string): string[] {
  const codes: string[] = [];
  let i = 0;
  while (i < format.length) {
    if (format[i] === "\\") {
      codes.push(String(parseInt(format.substring(i + 1, i + 4), 8)));
      i += 4;
    } else {
      codes.push(String(format.charCodeAt(i)));
      i += 1;
    }
  }
  return [
    "-NoProfile",
    "-Command",
    "$o=[Console]::OpenStandardOutput();$o.Write([byte[]](" + codes.join(",") + "),0," + codes.length + ")",
  ];
}

const buf = win ? execFileSync("powershell", psWrite(bytes)) : execFileSync("printf", [bytes]);
console.log(buf.length, points(buf.toString()));
console.log(points(buf.toString("utf8")) === points(buf.toString()));
const enc = win
  ? spawnSync("powershell", psWrite(bytes), { encoding: "utf8" })
  : spawnSync("printf", [bytes], { encoding: "utf8" });
console.log(points(enc.stdout as string));
console.log(
  points(
    win
      ? execFileSync("powershell", psWrite(bytes), { encoding: "utf-8" })
      : execFileSync("printf", [bytes], { encoding: "utf-8" }),
  ),
);
console.log(
  JSON.stringify(
    (win ? execFileSync("powershell", psWrite("\\357\\273\\277")) : execFileSync("printf", ["\\357\\273\\277"])).toString(),
  ),
);
