// ECMA-262 §9.1.1.1.5 SetMutableBinding throws a TypeError on a write to a
// const binding when it runs; bun refuses the file at build time, so the
// expected output comes from node.
// A `const` split loop whose body, or a closure in it, writes the loop
// variable: each write throws a TypeError when it runs, and the variable
// keeps its value.
const src = ["ab", "c", "def"].join(",");

const thrown: string[] = [];
for (const p of src.split(",")) {
  try {
    p = p + "!";
    thrown.push("no throw");
  } catch (e) {
    thrown.push((e as Error).constructor.name);
  }
  thrown.push(p.length + ":" + p.charCodeAt(0) + ":" + (p + "|"));
}
console.log("const head", thrown.join(" "));

const viaClosure: string[] = [];
for (const p of src.split(",")) {
  const w = () => {
    p += "!";
  };
  try {
    w();
    viaClosure.push("no throw");
  } catch (e) {
    viaClosure.push((e as Error).constructor.name);
  }
  viaClosure.push(p.length + ":" + p.charCodeAt(0) + ":" + (p + "|"));
}
console.log("const head closure", viaClosure.join(" "));
