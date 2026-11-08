// A closure returning a captured function-typed binding that is
// still undefined or null, one shadowed by a block binding of the same
// name, and one assigned a function declaration after its declaration;
// a closure whose own block binds the same name still returns the capture.

function top() {
  return 3;
}

function unset() {
  var f: () => any;
  const h = () => f;
  try {
    h()();
  } catch (e) {
    console.log("unset-call", e instanceof TypeError);
  }
  console.log("unset-read", h() === undefined, typeof h(), h() ?? "dflt");
  const r = h();
  try {
    r();
  } catch (e) {
    console.log("unset-copy", e instanceof TypeError);
  }
  f = () => 1;
  return h()();
}
console.log("unset", unset());

function nulled() {
  let f: (() => any) | null = null;
  const h = () => f;
  try {
    h()!();
  } catch (e) {
    console.log("null-call", e instanceof TypeError);
  }
  f = () => 2;
  return h()!();
}
console.log("null", nulled());

function shadowedByBlock(k: number) {
  let f: () => number = top;
  {
    let f: () => number = () => k;
    f();
  }
  const h = () => f;
  return h()();
}
console.log("block-shadow", shadowedByBlock(1));

function shadowInBlock(k: number) {
  let f: () => number = top;
  {
    let f: () => number = () => k;
    const h = () => f;
    console.log("inner", h()());
  }
  const h2 = () => f;
  return h2()();
}
console.log("shadow-in-block", shadowInBlock(5));

function shadowInCreator(k: number) {
  let f: () => number = () => k;
  const mk = () => {
    {
      let f: () => number = top;
      console.log("creator-block", f());
    }
    const h = () => f;
    return h;
  };
  return mk()()();
}
console.log("shadow-in-creator", shadowInCreator(4));

function assignedDecl() {
  var f: () => number;
  f = top;
  const h = () => f;
  return h()();
}
console.log("assigned-decl", assignedDecl());

function loopHead(k: number) {
  let out = 0;
  for (let f: () => number = () => k; out < 1; out++) {
    const h = () => f;
    out += h()();
  }
  return out;
}
console.log("loop-head", loopHead(6));

function ownBlockShadow(k: number) {
  let f: () => number = () => k;
  const h = () => {
    {
      let f = 1;
      console.log("own-block", f);
    }
    return f;
  };
  return h()();
}
console.log("own-block-shadow", ownBlockShadow(8));
