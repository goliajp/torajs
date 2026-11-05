// A `let` split loop whose body writes its variable: every read after
// the write sees the new value, through `.length`, `charCodeAt` and a
// join with a short literal alike.
function rows(n: number): string {
  const cells: string[] = [];
  for (let i = 0; i < n; i++) cells.push("c" + i + (i % 3 === 0 ? "xy" : ""));
  return cells.join(",");
}
const src = rows(Number("7"));

const lens: number[] = [];
const codes: number[] = [];
const joined: string[] = [];
for (let p of src.split(",")) {
  p = p + "|";
  lens.push(p.length);
  codes.push(p.charCodeAt(p.length - 1));
  joined.push(p + "|");
}
console.log("write", lens.join(" "), codes.join(" "), joined.join(" "));

const branch: string[] = [];
for (let p of src.split(",")) {
  if (p.length > 2) p = "Q" + p;
  branch.push(p.length + ":" + p.charCodeAt(0) + ":" + (p + "!"));
}
console.log("branch", branch.join(" "));

const nested: number[] = [];
for (let p of src.split(",")) {
  {
    if (true) {
      p = p + p;
    }
  }
  nested.push(p.length, p.charCodeAt(2));
}
console.log("nested", nested.join(" "));

const closure: string[] = [];
for (let p of src.split(",")) {
  const grow = () => {
    p = p + "~~";
  };
  grow();
  closure.push(p + "#", String(p.length), String(p.charCodeAt(p.length - 1)));
}
console.log("closure", closure.join(" "));

const untouched: number[] = [];
for (let p of src.split(",")) {
  untouched.push(p.length, p.charCodeAt(0));
}
console.log("read-only", untouched.join(" "));
