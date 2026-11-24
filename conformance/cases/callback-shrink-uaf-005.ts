// Map / Set iterator objects keep their place across a compaction and a
// clear, and a finished iterator stays finished
const m = new Map<number, number>();
for (let i = 0; i < 40; i++) m.set(i, i);
const keys: number[] = [];
for (const k of m.keys()) {
  keys.push(k);
  m.delete(k);
}
console.log("keys", keys.length, keys.join(","));

const s = new Set<number>([1, 2, 3]);
const it = s.values();
console.log(JSON.stringify(it.next()));
s.clear();
s.add(9);
console.log(JSON.stringify(it.next()), JSON.stringify(it.next()));

const m2 = new Map<string, number>([["a", 1]]);
const it2 = m2.entries();
console.log(JSON.stringify(it2.next()), JSON.stringify(it2.next()));
m2.set("b", 2);
console.log("after finish", JSON.stringify(it2.next()));
