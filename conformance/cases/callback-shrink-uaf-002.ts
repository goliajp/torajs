// a typed Map / Set forEach that deletes every visited key piles up
// enough tombstones to compact the table mid-walk; no live key may be
// skipped
const m = new Map<number, number>();
for (let i = 0; i < 40; i++) m.set(i, i * 10);
const visited: number[] = [];
m.forEach((v, k) => {
  visited.push(k);
  m.delete(k);
});
console.log("map visits", visited.length, visited.join(","), "size", m.size);

const s = new Set<number>();
for (let i = 0; i < 40; i++) s.add(i);
const sv: number[] = [];
s.forEach((v) => {
  sv.push(v);
  s.delete(v);
});
console.log("set visits", sv.length, sv.join(","), "size", s.size);

// deleting unvisited keys ahead of the walk: those are skipped, the rest
// are visited once each
const m2 = new Map<number, string>();
for (let i = 0; i < 40; i++) m2.set(i, "v" + i);
const v2: number[] = [];
m2.forEach((_, k) => {
  v2.push(k);
  if (k === 0) for (let j = 1; j < 30; j += 2) m2.delete(j);
});
console.log("ahead", v2.length, v2.join(","));
