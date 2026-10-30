// an object-literal accessor with only a setter reads undefined
let seen = 0;
const o = {
  base: 7,
  set sink(v: number) { seen = v; },
  get both(): number { return this.base; },
  set both(v: number) { this.base = v; },
};
console.log(o.sink);
const x = o.sink;
console.log(x === undefined, typeof o.sink, o.sink === undefined);
o.sink = 5;
console.log(seen, o.sink);
o.both = 9;
console.log(o.both, String(o.sink), o.sink ?? "fallback");
console.log("sink" in o, Object.keys(o).length);
const p = { set only(v: string) { console.log("set", v); } };
p.only = "a";
console.log([p.only].length, p.only);
const q = { set sink(v: number) { console.log("s", v); } };
console.log(q.sink);
q.sink = 1;
delete (q as any).sink;
console.log(q.sink, "sink" in q);
q.sink = 2;
console.log(q.sink);
