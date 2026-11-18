// A global regex answers every match with no index; an inline sticky
// literal matches only at its own lastIndex.

const g = /a/g;

function run(s: string): void {
  const m1 = s.match(g);
  console.log(m1 === null ? "miss" : m1.length, m1 === null ? "-" : m1.index);
  const m2 = s.match(/n/g);
  console.log(m2 === null ? "miss" : m2.length, m2 === null ? "-" : m2.index);
  const m3 = s.match(/b/y);
  console.log(m3 === null ? "miss" : m3.index);
  const m4 = s.match(/a/y);
  console.log(m4 === null ? "miss" : m4.index);
}

run("banana");
run("xyz");
