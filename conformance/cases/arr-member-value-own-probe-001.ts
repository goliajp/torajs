// named reads on a match array answer the own entry first, then the
// prototype chain: a hit, an own undefined that shadows the prototype,
// a deleted key, a key set again after the delete
(Array.prototype as any).groups = "proto groups";
(Array.prototype as any).index = "proto index";

const m = /b+/.exec("abbc");
if (m !== null) {
  console.log(m.index, m.input, m.groups);
  delete (m as any).index;
  console.log(m.index);
  (m as any).index = 42;
  console.log(m.index);
  delete (m as any).input;
  console.log(m.input);
  delete (m as any).groups;
  console.log(m.groups);
  (m as any).groups = undefined;
  console.log(m.groups);
}

const named = /(?<w>c)/.exec("abc");
if (named !== null) {
  console.log(named.index, named.input, named.groups.w);
}

const mm = "xyz".match(/y/);
if (mm !== null) {
  console.log(mm.index, mm.input, mm.groups);
  delete (mm as any).index;
  delete (Array.prototype as any).index;
  console.log(mm.index);
}

let total = 0;
for (let i = 0; i < 3; i++) {
  const r = /\d/.exec("ab" + i);
  if (r !== null) total += r.index + r.input.length;
}
console.log(total);

const d = /z/.exec("xz");
if (d !== null) {
  Object.defineProperty(d, "input", { value: "fixed", writable: false });
  console.log(d.input, d.index);
}
