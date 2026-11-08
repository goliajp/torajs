// a key inserted after a delete must not hide the keys placed after
// the deleted one: these keys put 1801 in front of 1796 and 1791 in a
// chain that wraps around the end of the table
const keys = [1493, 1775, 1777, 1782, 1788, 1791, 1796, 1797, 1801];

const m = new Map<number, string>();
for (const k of keys) m.set(k, "v" + k);
m.delete(1801);
m.set(4752, "v4752");
console.log(keys.map((k) => m.has(k)).join(" "), m.has(4752));
console.log(m.get(1796), m.get(1791), m.size);

const s = new Set<number>(keys);
s.delete(1801);
s.add(4752);
console.log(keys.map((k) => s.has(k)).join(" "), s.has(4752));

// connection ids: rising, a few open at once, closed out of order
const open = new Map<number, number>();
const live: number[] = [];
let next = 0;
let seed = 1;
let missing = 0;
for (let step = 0; step < 20000; step++) {
  seed = (seed * 75 + 74) % 65537;
  const r = seed >> 4;
  if (live.length < 16 && (live.length === 0 || r % 2 === 0)) {
    open.set(next, step);
    live.push(next);
    next += 1 + (r % 3);
  } else {
    const at = r % live.length;
    const id = live[at];
    live[at] = live[live.length - 1];
    live.pop();
    open.delete(id);
  }
  for (const id of live) if (!open.has(id)) missing++;
}
console.log(open.size, live.length, missing);
