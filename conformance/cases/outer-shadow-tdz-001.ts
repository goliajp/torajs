// §14.2.2 + §9.1.1.1.6 — a block or function body creates its own
// `let` / `const` bindings when it is entered, so a call written before
// the declaration reaches the inner, uninitialized binding and throws a
// ReferenceError, even though an outer binding of the same name is
// callable. The last case returns before the declaration; it still
// throws (bun 1.4 drops the unreachable declaration and calls the outer
// function, node throws), so the expected output is written by hand.
function h(x: number): number {
  return x / 2;
}
const top = (x: number) => x * 3;

function inBlock() {
  {
    const r = h(1);
    const h = () => "x";
    return r;
  }
}
function inBody() {
  const r = h(1);
  const h = () => "x";
  return r;
}
function letInBody() {
  const r = h(1);
  let h = () => "x";
  return r + h();
}
function outerLocal() {
  const k = (x: number) => x + 1;
  {
    const r = k(1);
    const k = () => "x";
    return r;
  }
}
function outerTopConst() {
  const r = top(1);
  const top = () => "x";
  return r;
}
function returnBefore() {
  {
    return h(1);
    const h = () => "x";
  }
}

function t(label: string, f: () => unknown) {
  try {
    console.log(label, f());
  } catch (e) {
    console.log(label, (e as Error).name);
  }
}
t("block", inBlock);
t("body", inBody);
t("let", letInBody);
t("outer local", outerLocal);
t("outer top const", outerTopConst);
t("return before", returnBefore);
console.log("outer still callable", h(4), top(2));
