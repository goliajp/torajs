// §14.7.4.2 / §14.7.5.7 + §14.2.2 — each iteration of a loop body is a
// fresh block, so a call written before the body's own `const` throws a
// ReferenceError on the first iteration, for `for`, `for-of` and
// `while`, although an outer function of the same name exists.
function h(x: number): number {
  return x / 2;
}

function forBody() {
  let out: unknown = 0;
  for (let i = 0; i < 2; i++) {
    const r = h(i);
    const h = () => "x";
    out = r;
  }
  return out;
}
function forOfBody() {
  let out: unknown = 0;
  for (const x of [1, 2]) {
    const r = h(x);
    const h = () => "x";
    out = r;
  }
  return out;
}
function whileBody() {
  let out: unknown = 0;
  let i = 0;
  while (i < 2) {
    i++;
    const r = h(i);
    const h = () => "x";
    out = r;
  }
  return out;
}

function t(label: string, f: () => unknown) {
  try {
    console.log(label, f());
  } catch (e) {
    console.log(label, (e as Error).name);
  }
}
t("for", forBody);
t("for-of", forOfBody);
t("while", whileBody);
console.log("outer", h(4));
