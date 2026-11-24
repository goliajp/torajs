// unfinished iterators that die in reference cycles, while the Map they
// walk lives on and keeps compacting
const m = new Map<number, number>();
for (let i = 0; i < 64; i++) m.set(i, i);
function ring(): void {
  const o: any = { it: m.keys() };
  o.it.next();
  o.self = o;
}
for (let r = 0; r < 20000; r++) ring();
let n = 0;
for (let i = 0; i < 64; i++) {
  m.delete(i);
  m.set(1000 + i, i);
}
m.forEach(() => n++);
console.log("size", m.size, "visited", n);
