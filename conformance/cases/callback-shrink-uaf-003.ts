// clear() inside forEach, then new keys: the walk visits the keys added
// after the clear
const m = new Map<number, number>();
for (let i = 0; i < 4; i++) m.set(i, i);
const seen: number[] = [];
m.forEach((v, k) => {
  seen.push(k);
  if (k === 0) {
    m.clear();
    m.set(10, 10);
    m.set(11, 11);
  }
});
console.log("map", seen.join(","), "size", m.size);

const s = new Set<string>(["a", "b", "c"]);
const ss: string[] = [];
s.forEach((v) => {
  ss.push(v);
  if (v === "a") {
    s.clear();
    s.add("x");
  }
});
console.log("set", ss.join(","), "size", s.size);
