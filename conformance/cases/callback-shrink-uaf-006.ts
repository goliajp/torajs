// Object.fromEntries over a Map where a key's toString deletes the
// entries already read: the deletes compact the table and the entries
// after that key are still read
const m = new Map<any, number>();
for (let i = 0; i < 20; i++) m.set("k" + i, i);
const mid = {
  toString(): string {
    for (let j = 0; j < 19; j++) m.delete("k" + j);
    return "mid";
  },
};
m.set(mid, 20);
for (let i = 21; i < 40; i++) m.set("k" + i, i);
const o = Object.fromEntries(m);
console.log(Object.keys(o).length, Object.keys(o).join(","));
console.log("size", m.size);
