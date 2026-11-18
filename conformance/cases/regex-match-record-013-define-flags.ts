// An own `flags` property defined on the regex: @@match reads it and
// takes the global path when it contains `g` (a subject with no match
// returns null at once), the non-global path otherwise.

const re = /a/;
const q = /n/;
Object.defineProperty(re, "flags", { value: "g" });
Object.defineProperty(q, "flags", { value: "" });

function run(s: string): void {
  const m = s.match(re);
  if (m !== null) {
    console.log(m.length, m.index, m[0]);
  } else {
    console.log("miss");
  }
  const n = s.match(q);
  if (n !== null) {
    console.log(n.length, n.index, n[0]);
  } else {
    console.log("miss");
  }
}

run("xyz");
run("bnb");
