// Two literals spell the same pattern and flags; each binding matches
// on its own object.

const re = /a(b)?/;
const o = /a(b)?/;

function run(s: string): void {
  const m = s.match(re);
  if (m !== null) console.log(m.index, m[0], m[1]);
  const n = s.match(o);
  if (n !== null) console.log(n.index, n[0], n[1]);
  console.log(re.source === o.source);
}

run("xab");
run("xa");
