// iteration answers the sort-and-combine list (Fetch §2.2): names
// lowercased and sorted by byte, the values of a name joined with ", ",
// except set-cookie, which yields each of its values; each step of an
// iterator reads that list again (WebIDL §3.7.9), so a change made while
// iterating is seen by the steps after it. The expected output is the
// spec's and node's: bun yields set-cookie after every other name, where
// sort and combine (Fetch §2.2) keeps it in its sorted place
const h = new Headers();
h.append("Zeta", "z");
h.append("alpha", "a1");
h.append("Set-Cookie", "s1");
h.append("ALPHA", "a2");
h.append("b-2", "b");
h.append("set-cookie", "s2");
h.append("B_1", "b1");
console.log(JSON.stringify([...h]));
console.log(JSON.stringify([...h.keys()]));
console.log(JSON.stringify([...h.values()]));
for (const [k, v] of h) {
  console.log(k, "=", v);
}
for (const pair of h.entries()) {
  console.log(pair.length, pair[0]);
}

const m = new Headers({ b: "1", d: "2" });
const it = m.keys();
console.log(JSON.stringify(it.next()));
m.append("a", "0");
m.append("c", "x");
console.log(JSON.stringify(it.next()));
console.log(JSON.stringify(it.next()));
m.delete("a");
console.log(JSON.stringify(it.next()));
console.log(JSON.stringify(it.next()));

const n = new Headers({ a: "1", b: "2", c: "3" });
const seen: string[] = [];
for (const [k] of n) {
  seen.push(k);
  if (k === "a") {
    n.delete("b");
    n.append("d", "4");
  }
}
console.log(JSON.stringify(seen));
