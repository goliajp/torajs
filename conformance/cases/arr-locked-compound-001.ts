// a compound assignment or a step on a locked Array<any> element, or on
// an index defineProperty made read-only, refuses the write
function t(name: string, f: () => void) {
  try { f(); console.log(name, "no throw") } catch (x) { console.log(name, (x as Error).constructor.name) }
}
const a: any[] = [1, 2]; Object.freeze(a);
t("a+=", () => { a[0] += 1 }); t("a++", () => { a[1]++ }); t("--a", () => { --a[1] }); t("a??=", () => { a[0] ??= 3 });
t("a||=", () => { a[0] ||= 3 }); t("a&&=", () => { a[0] &&= 3 }); t("a**=", () => { a[0] **= 2 }); t("a oob+=", () => { a[4] += 1 });
const b: Array<any> = [1, "s"]; Object.seal(b);
t("b+=", () => { b[1] += "t" }); t("b oob++", () => { b[2]++ });
const n: number[] = [1, 2, 3]; Object.defineProperty(n, 1, { writable: false });
t("n=", () => { n[1] = 5 }); t("n+=", () => { n[1] += 5 }); t("n++", () => { n[1]++ }); t("n ok", () => { n[0] += 1 });
const m: number[] = [1, 2]; Object.freeze(m);
t("m+=", () => { m[0] += 1 }); t("m++", () => { m[1]++ }); t("m oob++", () => { m[5]++ });
const s: string[] = ["x"]; Object.defineProperty(s, 0, { writable: false });
t("s+=", () => { s[0] += "y" });
const d: any[] = [1, 2, 3]; Object.defineProperty(d, 2, { writable: false });
t("d=", () => { d[2] = 0 }); t("d++", () => { d[2]++ }); t("d ok", () => { d[0] = 9 });
console.log(a, b, n, m, s, d);
