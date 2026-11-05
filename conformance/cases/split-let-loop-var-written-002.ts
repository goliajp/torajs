// A `let` split loop whose body writes its variable through compound
// assignment and destructuring assignment. Every read after the write
// sees the new value. (`p++` on a string is a type error, TS2356.)
function rows(n: number): string {
  const cells: string[] = [];
  for (let i = 0; i < n; i++) cells.push("c" + i + (i % 2 === 0 ? "yz" : ""));
  return cells.join(",");
}
const src = rows(Number("4"));

const plus: string[] = [];
for (let p of src.split(",")) {
  p += "x";
  plus.push(p.length + ":" + p.charCodeAt(0) + ":" + (p + "|"));
}
console.log("+=", plus.join(" "));

const arr: string[] = [];
for (let p of src.split(",")) {
  [p] = [p + "[]"];
  arr.push(p.length + ":" + p.charCodeAt(0) + ":" + (p + "|"));
}
console.log("[p]", arr.join(" "));

const obj: string[] = [];
for (let p of src.split(",")) {
  const o = { a: "o" + p };
  ({ a: p } = o);
  obj.push(p.length + ":" + p.charCodeAt(0) + ":" + (p + "|"));
}
console.log("{a:p}", obj.join(" "));

const swap: string[] = [];
let other = "Z";
for (let p of src.split(",")) {
  [p, other] = [other, p];
  swap.push(p.length + ":" + p.charCodeAt(0) + ":" + (p + "|"));
}
console.log("swap", swap.join(" "), other);
