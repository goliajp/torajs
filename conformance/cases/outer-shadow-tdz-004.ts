// §14.2.2 + §9.1.1.1.6 — the outer binding is not what a read before a
// block's own declaration reaches, so its type does not decide whether
// the program compiles: calling it with arguments it does not take,
// storing it in a slot of another type, or returning it from a function
// whose other path returns something else are all legal programs that
// throw a ReferenceError at the read.
function h(x: number): number {
  return x / 2;
}

function wrongArguments() {
  {
    const r = h("a", "b");
    const h = (a: string, b: string) => a + b;
    return r;
  }
}
function wrongSlot() {
  {
    const r: string = h;
    const h = "s";
    return r;
  }
}
function wrongReturn() {
  if (Date.now() > 0) {
    return h;
  }
  const h = () => "x";
  return h;
}

function t(label: string, f: () => unknown) {
  try {
    console.log(label, f());
  } catch (e) {
    console.log(label, (e as Error).name);
  }
}
t("arguments", wrongArguments);
t("slot", wrongSlot);
t("return", wrongReturn);
console.log("outer", h(4));
