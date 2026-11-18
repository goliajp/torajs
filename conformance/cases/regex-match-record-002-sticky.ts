// `/y` without `g`: `s.match(re)` is RegExpExec, so each call matches
// exactly at lastIndex, advances it on a hit and resets it on a miss;
// the program also writes lastIndex between calls.

const re = /(\w)(\d)/y;

function run(s: string): void {
  re.lastIndex = 0;
  let n = 0;
  for (let i = 0; i < 6; i = i + 1) {
    const m = s.match(re);
    if (m === null) {
      console.log("miss", re.lastIndex);
      continue;
    }
    n = n + 1;
    console.log(n, m.index, m[1], m[2].length, re.lastIndex);
    if (n === 2) {
      re.lastIndex = 0;
    }
  }
  console.log("end", re.lastIndex);
}

run("a1b2c3");
run("a1 b2");
run("");
