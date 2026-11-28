// §14.2.2 + §13.3.6.1 — the callee of a member access, a `.call`, an
// optional call and a spread call is evaluated first; written before
// the block's own declaration it is the uninitialized inner binding,
// so each throws a ReferenceError instead of reaching the outer
// function of the same name.
function h(x: number): number {
  return x / 2;
}

function memberName() {
  {
    const r = h.name;
    const h = () => "x";
    return r;
  }
}
function dotCall() {
  {
    const r = h.call(null, 1);
    const h = () => "x";
    return r;
  }
}
function optionalCall() {
  {
    const r = h?.(1);
    const h = () => "x";
    return r;
  }
}
function spreadCall() {
  {
    const a = [1];
    const r = h(...a);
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
t("name", memberName);
t("call", dotCall);
t("optional", optionalCall);
t("spread", spreadCall);
console.log("outer", h.name, h(4));
