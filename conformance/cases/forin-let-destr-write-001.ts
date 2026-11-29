// A `let` head's destructured names in for-in are mutable bindings; the
// key string destructures into its characters.
const o: Record<string, number> = { ab: 1, cd: 2, e: 3 };
for (let [c, d] in o) {
  c = c.toUpperCase();
  d = d === undefined ? "-" : d + d;
  console.log(c, d);
}
const seen: (() => string)[] = [];
for (let [first] in o) {
  seen.push(() => first);
  first = first + first;
}
console.log(seen.map((f) => f()).join(" "), Object.keys(o).join(","));
