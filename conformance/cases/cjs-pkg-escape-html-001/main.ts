// escape-html@1.0.3 from npm, as published: a strict CommonJS package
// whose module.exports is a function declared below the write
const escapeHtml = require("escape-html");
const inputs: any[] = [
  "plain text",
  "",
  "<script>alert(\"x\")</script>",
  "Tom & Jerry's",
  "a<b>c&d\"e'f",
  "&amp; already",
  ">>><<<",
  "trailing &",
  "日本語 <タグ>",
  42,
  null,
  undefined,
  true,
  { toString: () => "<obj>" },
];
for (const s of inputs) {
  console.log(JSON.stringify(escapeHtml(s)));
}
console.log(typeof escapeHtml, escapeHtml.name, escapeHtml.length);
let big = "";
for (let i = 0; i < 1000; i++) big += i % 3 === 0 ? "<&>" : "x";
console.log(escapeHtml(big).length);
