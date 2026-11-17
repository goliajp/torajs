// the re-initialising method found by walking the regexp prototype
// and called on a top-level const: the replace that follows sees the
// new pattern's groups
const s = process.argv[2] ?? "zbz";
const re = /(a)/;
for (const n of Object.getOwnPropertyNames(RegExp.prototype)) {
  const d = Object.getOwnPropertyDescriptor(RegExp.prototype, n);
  if (d !== undefined && typeof d.value === "function" && d.value.length === 2 && n.length === 7) d.value.call(re, "b");
}
console.log(s.replace(re, (m: string, p1: string) => m + p1));
