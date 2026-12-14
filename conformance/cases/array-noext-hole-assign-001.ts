// a deleted index of a non-extensible array is absent: assigning it adds a key
function t(fn: () => void): string {
  try { fn(); return "ok"; } catch (e: any) { return e.constructor.name; }
}
for (const how of ["open", "noext"]) {
  const a: any = [1, 2, 3];
  delete a[0];
  if (how === "noext") Object.preventExtensions(a);
  console.log(how, "hole", t(() => { a["0"] = 9; }), "0" in a, a[0], a.length);
  console.log(how, "kept", t(() => { a["1"] = 5; }), a[1]);
  const b: any = [1, 2, 3];
  if (how === "noext") Object.preventExtensions(b);
  delete b[2];
  console.log(how, "delete-after", t(() => { b["2"] = 7; }), "2" in b, b.length);
}
