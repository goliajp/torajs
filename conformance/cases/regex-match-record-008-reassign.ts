// `m = t.match(re)` re-assigns from the same regex. Each call takes a
// share of its subject and releases the previous one; between the
// release and the next read, a same-sized string is allocated so that
// a subject released too early would be overwritten.

const re = /(\d+)/;

function run(a: string, b: string, c: string): void {
  let m = a.match(re);
  for (let i = 1; i <= 3; i = i + 1) {
    if (m !== null) {
      const filler = "#".repeat(m.input.length) + String(i);
      console.log(i, m.index, m[1], m.input, filler.length);
    } else {
      console.log(i, "miss");
    }
    const t = (i === 1 ? b : c) + "!" + String(i);
    m = t.match(re);
  }
  if (m !== null) console.log("last", m.index, m[1], m.input);
}

run("ab12", "x", "c345d");
run("", "99", "7");
