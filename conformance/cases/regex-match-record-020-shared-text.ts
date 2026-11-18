// Two literals spelling the same pattern, one of them recompiled
// through a key the program builds at run time.

const re = /a/;
const o = /a/;
const k = ["comp", "ile"].join("");

function run(): void {
  (o as any)[k]("a", "g");
  const m = "a".match(re);
  if (m) console.log(m[0]);
  console.log(o.lastIndex, re.lastIndex);
}

run();
