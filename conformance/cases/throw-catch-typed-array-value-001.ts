// A number array caught as `number[]`, integers and fractions alike,
// reads back its own values through every array use.

function sum(x: number[]): number {
  let s = 0;
  for (const v of x) s += v;
  return s;
}

const xs = [3, 1.5, -2, 0.25];
try { throw xs; } catch (e: number[]) {
  console.log(e[0] + 1, e[1] * 2);
  const n: number = e[1];
  console.log(n, typeof n);
  let s = 0;
  for (const x of e) s += x;
  console.log(s);
  console.log(e.reduce((a, b) => a + b, 0));
  const m: number[] = e.map((x) => x * 2);
  console.log(m.join(","), m.length);
  console.log(sum(e));
  console.log([...e].join(","));
  e.sort((a, b) => a - b);
  console.log(e.join(","), xs.join(","));
  console.log(e.indexOf(1.5), e.includes(-2), e.filter((x) => x > 0).length);
}

const ints = [7, 8, 9];
try { throw ints; } catch (e: number[]) {
  console.log(e.reduce((a, b) => a + b, 0), sum(e), e[2] - e[0]);
}

const odd = [NaN, -0, 1e300];
try { throw odd; } catch (e: number[]) {
  console.log(Number.isNaN(e[0]), Object.is(e[1], -0), e[2] / 1e299);
}

const ys: number[] = [2, 4, 7];
const halves = ys.map((x) => x * 0.5);
try { throw halves; } catch (e: number[]) {
  console.log(e === halves, e.join(","), sum(e));
}
