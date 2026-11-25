// for-of whose body shortens the source and then reads the loop variable
const xs: string[] = [];
for (let i = 0; i < 5; i++) { xs[i] = "v" + i; }
const junk: string[] = [];
let seen = "";
for (const v of xs) {
  if (v === "v1") { xs.length = 1; for (let i = 0; i < 8; i++) junk[junk.length] = "x" + i + junk.length; }
  seen += v + "|" + v.length + ",";
}
console.log(seen, xs.length);
