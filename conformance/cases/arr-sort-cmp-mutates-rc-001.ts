// Many rounds of sorts whose comparator shrinks, empties or re-sorts
// an object array: every element read afterwards is alive.
class Box { x: number; s: string; constructor(x: number) { this.x = x; this.s = "box-" + x + "-" + "y".repeat(24); } }
const keep: Box[] = [];
let total = 0;
for (let r = 0; r < 300; r++) {
  const xs: Box[] = [];
  for (let i = 0; i < 12; i++) xs.push(new Box((i * 7 + r) % 12));
  let once = 0;
  const mode = r % 3;
  xs.sort((a, b) => {
    if (once === 0) {
      once = 1;
      if (mode === 0) { xs.pop(); xs.pop(); }
      else if (mode === 1) { xs.length = 0; for (let k = 0; k < 16; k++) keep.push(new Box(1000 + k)); }
      else { xs.sort((p, q) => p.x - q.x); }
    }
    return b.x - a.x;
  });
  for (const b of xs) total += b.x + b.s.length;
  if (keep.length > 64) keep.length = 0;
}
console.log("total", total);
