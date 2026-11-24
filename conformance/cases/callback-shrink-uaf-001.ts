// Set.prototype.difference walks its result while deleting from it: the
// deletes compact the entry table mid-walk and every element must still
// be tested and removed
const big = { size: 1e9, has: (_: unknown) => true, keys: () => [][Symbol.iterator]() };
const s = new Set<number>(Array.from({ length: 100 }, (_, i) => i));
const d = s.difference(big);
console.log("difference size", d.size, "source size", s.size);
const seen: unknown[] = [];
const some = {
  size: 1e9,
  has: (v: unknown) => {
    seen.push(v);
    return (v as number) % 3 !== 0;
  },
  keys: () => [][Symbol.iterator](),
};
const d2 = new Set<number>(Array.from({ length: 60 }, (_, i) => i)).difference(some);
console.log("tested", seen.length, "kept", [...d2].join(","));
