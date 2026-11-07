// Object.is on a split part: next to a string, another part, itself cast
// to any, a boxed value, and alone
function count(s: string, probe: any): number[] {
  const out = [0, 0, 0, 0, 0, 0];
  let prev = "";
  for (const p of s.split(",")) {
    if (Object.is(p, "e")) out[0]++;
    if (Object.is("e", p)) out[1]++;
    if (Object.is(p as any, "e")) out[2]++;
    if (Object.is(probe, p as any)) out[3]++;
    if (Object.is(p)) out[4]++;
    if (Object.is(p, prev)) out[5]++;
    prev = p;
  }
  return out;
}
function pairs(s: string): number {
  let n = 0;
  const parts: string[] = [];
  for (const p of s.split(" ")) parts.push(p);
  for (const p of s.split(" ")) {
    for (const q of s.split(" ")) if (Object.is(p, q)) n++;
  }
  return n * 100 + parts.length;
}
console.log(JSON.stringify(count("ab,e,e,g,e", "e")));
console.log(JSON.stringify(count("e,,x", 1)));
console.log(pairs("a b a c"));
