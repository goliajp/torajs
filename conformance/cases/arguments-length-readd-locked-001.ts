// §10.4.4 gives an arguments object an ordinary data length: once deleted,
// a locked object takes no assignment that would add it back
function t(fn: () => void): string { try { fn(); return "ok"; } catch (e: any) { return e.constructor.name; } }
function f(..._r: any[]) { return arguments; }
function g(this: any) { return arguments; }
for (const how of ["open", "noext", "sealed", "frozen"]) {
  const a: any = g.call(null, 1, 2);
  const del = t(() => { delete a.length; });
  if (how === "noext") Object.preventExtensions(a);
  if (how === "sealed") Object.seal(a);
  if (how === "frozen") Object.freeze(a);
  console.log(how, del, t(() => { a.length = 7; }), "length" in a, a.length);
}
