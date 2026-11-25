// for await over an array whose body shortens it
async function main(): Promise<void> {
  const xs: string[] = [];
  for (let i = 0; i < 5; i++) { xs[i] = "v" + i; }
  const junk: string[] = [];
  let seen = "";
  for await (const v of xs) {
    seen += v + "|" + v.length + ",";
    if (v === "v1") { xs.length = 2; for (let i = 0; i < 8; i++) junk.push("x" + i + junk.length); }
  }
  console.log(seen, xs.length);
}
main();
