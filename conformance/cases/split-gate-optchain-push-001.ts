// Split products reached through an optional-chain member and through a
// string-literal key, each array then grown with an owned string, with
// the heap reused in between so a dangling view would read garbage.
function churn(): void {
  const j: string[] = [];
  for (let i = 0; i < 64; i++) j.push("wwwwwwwwwwww" + i);
}
const src: string | undefined = process.argv[2] ?? ["a,bb", "ccc"].join(",");
const parts = src?.split(",");
if (parts !== undefined) {
  parts.push("own-" + parts.length + src);
  churn();
  console.log(parts.join("|"), parts.length, parts[0].length, parts[3]);
}
const s: string = ["x;yy", "zzz"].join(";");
const keyed = s["split"](";");
keyed.push("own-" + s);
churn();
console.log(keyed.join("|"), keyed.length, keyed[1], keyed[3].length);
