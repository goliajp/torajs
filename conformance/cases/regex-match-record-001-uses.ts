// A non-global `s.match(re)` result that is only null-tested, read as
// `m.index` / `m.input`, indexed by a constant and measured: the same
// uses the exec form admits, spelled with match, through a top-level
// regex const and through an inline literal.

const re = /([a-z]+)=(\d+)/;

function viaName(line: string, round: number): number {
  let total = 0;
  for (let i = 0; i < round; i = i + 1) {
    const m = line.match(re);
    if (m !== null) {
      total = total + m.index + m[1].length + parseInt(m[2], 10) + m.input.length;
      if (i === 0) console.log(m.index, m[0], m[1], m[2], m.input);
    } else if (i === 0) {
      console.log("miss", m === null);
    }
  }
  return total;
}

function viaLiteral(line: string): number {
  const m = line.match(/(\d)(\d)?/);
  if (!m) {
    console.log("miss");
    return 0;
  }
  console.log(m.index, m[0], m[1], m[2], m.input.length, m ? "hit" : "no");
  return m.index + m[0].length;
}

function missRead(): void {
  const m = "zzz".match(re);
  try {
    console.log(m.index);
  } catch (e) {
    console.log("miss read throws", e instanceof TypeError);
  }
}

console.log(viaName("a=1;bb=22", 3), viaName("=5;x7;dd=44;", 2), viaName("", 2));
console.log(viaName("no pair here", 1), viaName("zz=9", 4));
console.log(viaLiteral("ab12"), viaLiteral("x7"), viaLiteral("none"));
missRead();
