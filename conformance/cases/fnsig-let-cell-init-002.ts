// A closure returned from a call and bound through a cast or a comma
// stays alive for as long as the binding does: allocations made before
// the call cannot reuse its memory or the string it captured.
type F = (s: string) => boolean;

function mk(tag: string): F {
  const t = tag.repeat(3);
  return (s) => s === t;
}

function run(): number {
  const h: F = (0, mk("ab"));
  const i: F = mk("cd") as F;
  const others: F[] = [];
  const junk: string[] = [];
  for (let n = 0; n < 200; n++) {
    others.push(mk("e" + n));
    junk.push("z".repeat((n % 7) + 6));
  }
  let hits = 0;
  for (let n = 0; n < 200; n++) {
    if (h("ababab")) hits++;
    if (i("cdcdcd")) hits++;
    if (h("x") || i("y")) hits += 1000;
  }
  console.log(h("ababab"), i("cdcdcd"), others[7]("e7e7e7"), junk.length);
  return hits;
}
console.log(run());
console.log(run());
