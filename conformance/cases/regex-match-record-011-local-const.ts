// A regex const declared inside the function, not at the top level.

function run(s: string): number {
  const re = /c+/;
  const m = s.match(re);
  if (m === null) return -1;
  return m.index + m[0].length;
}

console.log(run("abccd"), run("xyz"), run("c"));
