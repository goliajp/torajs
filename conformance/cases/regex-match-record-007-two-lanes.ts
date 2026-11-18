// Two bindings of the same regex in one program: one only null-tested
// and measured as `m[0].length`, the other reads `m.index`.

const re = /o+/;

function run(w: string): number {
  let len = 0;
  const a = w.match(re);
  if (a !== null) len = len + a[0].length;
  const b = w.match(re);
  if (b !== null) len = len + 100 * b.index;
  return len;
}

console.log(run("foo"), run("bar"), run("zoo"), run("o"));
