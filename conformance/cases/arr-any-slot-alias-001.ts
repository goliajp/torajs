// A typed array binding handed an `any` value holds that same array:
// `s === r`, and a write through either is seen through the other.
function bound(q: any) {
  const r = q.split("&");
  const s: string[] = r;
  console.log("bound", s.length, s[0], s[s.length - 1], s === r);
  s.push("n");
  console.log("bound-push", r.length, r[r.length - 1], s.join("|"));
}
function assigned(q: any) {
  const r = q.split("&");
  let s: string[] = [];
  s = r;
  console.log("assigned", s.length, s[0], s === r);
}
function nums(q: any) {
  const r = q.map((x: number) => x * 2);
  const s: number[] = r;
  s[0] = 7.5;
  console.log("nums", r[0], s[0] + s[1], s === r);
  r[1] = 10;
  console.log("nums-back", s[1], s.length);
}
function owned(q: any) {
  const s: number[] = q.map((x: number) => x + 1);
  console.log("owned", s[0], s.length);
}
function held(o: any) {
  const s: number[] = o.items();
  s[0] = 42;
  console.log("held", o.xs[0], s === o.xs);
}
let last: string[] = [];
function rows(lines: any) {
  for (let i = 0; i < lines.length; i++) last = lines[i].split(",");
  return last;
}

bound("u&v&w");
bound({ split: (sep: string) => ["x" + sep, "y"] });
assigned("a&b");
nums([1, 2]);
owned([3, 4]);
const box = { xs: [1, 2], items() { return this.xs; } };
held(box);
const got = rows(["a,b", "c,d,e"]);
console.log("rows", got === last, last.length, last[2]);
