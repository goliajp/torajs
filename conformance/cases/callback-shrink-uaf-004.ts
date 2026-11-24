// forEach through an untyped receiver: the same compaction and clear
// rules on the runtime kernel's walk
const m: any = new Map();
for (let i = 0; i < 40; i++) m.set(i, i);
const seen: number[] = [];
m.forEach((_v: any, k: any) => {
  seen.push(k);
  m.delete(k);
});
console.log("any map", seen.length, seen.join(","));

const s: any = new Set();
for (let i = 0; i < 4; i++) s.add(i);
const ss: number[] = [];
s.forEach((v: any) => {
  ss.push(v);
  if (v === 0) {
    s.clear();
    s.add(7);
  }
});
console.log("any set", ss.join(","));
