// A closure returning a captured binding resolved at the right
// declaration: a block `let` over a parameter of the same name, a
// `for (… of …)` variable, a `catch` parameter, a `var` that only
// redeclares a parameter, and a copy (`let f = g`) whose source is
// read where the copy is declared, not where the closure is created.

function top() {
  return 3;
}
function top2() {
  return 4;
}

function paramShadowed(f: () => number) {
  {
    let f: any = () => 7;
    const h = (): (() => number) => f;
    return h()();
  }
}
console.log("param-shadowed", paramShadowed(() => 1));

function forOfClosures(k: number) {
  const fs: (() => number)[] = [() => k, () => k + 1];
  let s = 0;
  for (const f of fs) {
    const h = () => f;
    s += h()();
  }
  return s;
}
console.log("for-of-closures", forOfClosures(1));

function forOfDecls() {
  const fs: (() => number)[] = [top, top2];
  let s = 0;
  for (const f of fs) {
    const h = () => f;
    s += h()();
  }
  return s;
}
console.log("for-of-decls", forOfDecls());

function forOfMixed(k: number) {
  const fs: (() => number)[] = [top, () => k];
  let s = 0;
  for (const f of fs) {
    const h = () => f;
    s += h()();
  }
  return s;
}
console.log("for-of-mixed", forOfMixed(5));

function forOfAny(k: number) {
  const fs: any[] = [() => k];
  for (const f of fs) {
    const h = (): (() => number) => f;
    console.log("for-of-any", h()());
  }
}
forOfAny(5);

function forOfInnerShadow(k: number) {
  const fs: (() => number)[] = [() => k];
  for (const f of fs) {
    {
      let f = top;
      f();
    }
    const h = () => f;
    return h()();
  }
  return 0;
}
console.log("for-of-inner-shadow", forOfInnerShadow(6));

try {
  throw () => 9;
} catch (f: any) {
  const h = (): (() => number) => f;
  console.log("catch-any", h()());
}

function catchInFn() {
  try {
    throw () => 8;
  } catch (f: any) {
    const h = (): (() => number) => f;
    return h()();
  }
}
console.log("catch-in-fn", catchInFn());

function varRedeclaresParam(f: () => number) {
  var f;
  const h = () => f;
  return h()();
}
console.log("var-redeclares-param", varRedeclaresParam(top));

function copyFromDecl(k: number) {
  let g: () => number = top;
  let f = g;
  {
    let g: any = () => k;
    g();
    const h = (): (() => number) => f;
    return h()();
  }
}
console.log("copy-from-decl", copyFromDecl(1));

function copyFromDeclClosure(k: number) {
  let g: () => number = () => k;
  let f = g;
  {
    let g = top;
    g();
    const h = () => f;
    return h()();
  }
}
console.log("copy-from-decl-closure", copyFromDeclClosure(2));

function catchUntyped(): number {
  try {
    throw () => 7;
  } catch (e) {
    const h = (): (() => number) => e;
    return h()();
  }
}
console.log("catch-untyped", catchUntyped());

function catchUnknown(): number {
  try {
    throw () => 6;
  } catch (e: unknown) {
    const h = (): (() => number) => e;
    return h()();
  }
}
console.log("catch-unknown", catchUnknown());
