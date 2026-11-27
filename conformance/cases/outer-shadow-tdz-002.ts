// §14.2.2 + §9.1.1.1.6 — a value read written before a block's own
// `let` / `const` throws a ReferenceError whatever the outer binding of
// the same name holds: a number, an object, a function returned or
// used inside a template or a conditional. The returned function is
// still the uninitialized inner binding (bun 1.4 answers the outer
// function there, node throws), so the expected output is written by
// hand.
const n = 5;
const o = { k: 1 };
function h(x: number): number {
  return x / 2;
}

function readNumber() {
  {
    const r = n + 1;
    const n = "s";
    return r;
  }
}
function readObject() {
  {
    const r = o.k;
    const o = { k: "inner" };
    return r;
  }
}
function returnFn() {
  if (n > 0) {
    return h;
  }
  const h = () => "x";
  return h;
}
function inTemplate() {
  {
    const r = `v=${h(1)}`;
    const h = () => "x";
    return r;
  }
}
function inConditional() {
  {
    const r = n > 0 ? h(1) : 0;
    const h = () => "x";
    return r;
  }
}

function t(label: string, f: () => unknown) {
  try {
    console.log(label, f());
  } catch (e) {
    console.log(label, (e as Error).name);
  }
}
t("number", readNumber);
t("object", readObject);
t("return fn", returnFn);
t("template", inTemplate);
t("conditional", inConditional);
console.log("outer", n, o.k, h(4));
