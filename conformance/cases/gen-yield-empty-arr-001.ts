// A generator yielding an empty array literal, or one holding an empty
// array, under an array yield type: the value read from the step takes
// that type and is pushed into after. A function generator, a nested
// literal, a class method generator, for-of and a step read by hand.
function* nums(): Generator<number[]> {
  yield [];
  yield [1];
  const t: number[] = [];
  yield t;
}
function* strs(): Generator<string[]> {
  yield [];
  yield ["s"];
}
function* nested(): Generator<number[][]> {
  yield [[]];
  yield [[], [2]];
}
class Src {
  *items(): Generator<number[]> {
    yield [];
  }
}

function show() {
  const out: number[][] = [];
  for (const xs of nums()) {
    xs.push(out.length + 10);
    out.push(xs);
  }
  console.log({ v: out });
  const it = nums();
  const r = it.next().value;
  r.push(1);
  console.log(r);

  const ss: string[][] = [];
  for (const xs of strs()) {
    xs.push("t");
    ss.push(xs);
  }
  console.log(ss);

  for (const xss of nested()) {
    xss[0].push(3);
    console.log({ v: xss });
  }

  for (const xs of new Src().items()) {
    xs.push(4);
    console.log({ v: xs });
  }
}
show();
